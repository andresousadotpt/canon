use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{ConnectInfo, DefaultBodyLimit, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::config::Limits;
use super::index::{self, Index, IndexError, SearchHit, SearchQuery};
use super::pin;

const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_QUERY_STRING_BYTES: usize = 4096;
const MAX_QUERY_BYTES: usize = 512;
const MAX_RESULTS: usize = 50;
const DEFAULT_LIMIT: usize = 10;
// The quota refills per minute, so a minute is always long enough to wait.
const RETRY_AFTER_SECONDS: &str = "60";
const LIMITER_CLEANUP_INTERVAL: Duration = Duration::from_secs(60);

type Limiter = Arc<DefaultKeyedRateLimiter<IpAddr>>;

pub fn router(index: Index, limits: Limits) -> Router {
    let quota = Quota::per_minute(limits.requests_per_minute).allow_burst(limits.burst);
    let limiter: Limiter = Arc::new(RateLimiter::keyed(quota));
    spawn_limiter_cleanup(Arc::clone(&limiter));
    Router::new()
        .route("/api/search", get(search))
        .route("/api/get", get(get_entry))
        .with_state(index)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn(request_limits))
        .layer(middleware::from_fn_with_state(limiter, rate_limit))
}

// PERF: the limiter keeps one entry per client address; dropping idle ones
// stops a stream of new addresses from growing it without bound.
fn spawn_limiter_cleanup(limiter: Limiter) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(LIMITER_CLEANUP_INTERVAL);
        loop {
            interval.tick().await;
            limiter.retain_recent();
            limiter.shrink_to_fit();
        }
    });
}

async fn rate_limit(
    State(limiter): State<Limiter>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    if limiter.check_key(&client.ip()).is_err() {
        let mut response = ApiError::TooManyRequests.into_response();
        response.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from_static(RETRY_AFTER_SECONDS),
        );
        return response;
    }
    next.run(request).await
}

async fn request_limits(request: Request, next: Next) -> Response {
    let query_bytes = request.uri().query().map_or(0, str::len);
    if query_bytes > MAX_QUERY_STRING_BYTES {
        return ApiError::QueryStringTooLong.into_response();
    }
    let declared_body = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    if declared_body.is_some_and(|bytes| bytes > MAX_BODY_BYTES) {
        return ApiError::BodyTooLarge.into_response();
    }
    next.run(request).await
}

#[derive(Deserialize)]
struct SearchParams {
    q: String,
    language: Option<String>,
    tags: Option<String>,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct SearchResponse {
    results: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct GetParams {
    id: String,
}

#[derive(Serialize)]
struct GetResponse {
    id: String,
    version: String,
    language: String,
    pin: String,
    code: String,
}

enum ApiError {
    QueryTooLong,
    QueryStringTooLong,
    BodyTooLarge,
    TooManyRequests,
    NoSearchWords,
    NotFound,
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::QueryTooLong => (
                StatusCode::BAD_REQUEST,
                format!("the query is longer than {MAX_QUERY_BYTES} bytes"),
            ),
            Self::QueryStringTooLong => (
                StatusCode::URI_TOO_LONG,
                "the query string is too long".to_string(),
            ),
            Self::BodyTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "the request body is too large".to_string(),
            ),
            Self::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                "too many requests; slow down".to_string(),
            ),
            Self::NoSearchWords => (
                StatusCode::BAD_REQUEST,
                "the query has no letters or digits to search for".to_string(),
            ),
            Self::NotFound => (StatusCode::NOT_FOUND, "no entry with that id".to_string()),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal error".to_string(),
            ),
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

impl From<IndexError> for ApiError {
    fn from(error: IndexError) -> Self {
        eprintln!("canon serve: index error: {error}");
        Self::Internal
    }
}

async fn search(
    State(index): State<Index>,
    Query(params): Query<SearchParams>,
) -> Result<Json<SearchResponse>, ApiError> {
    if params.q.len() > MAX_QUERY_BYTES {
        return Err(ApiError::QueryTooLong);
    }
    let words = index::query_words(&params.q);
    if words.is_empty() {
        return Err(ApiError::NoSearchWords);
    }
    let tags: Vec<String> = params
        .tags
        .iter()
        .flat_map(|tags| tags.split(','))
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect();
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_RESULTS);
    let results = tokio::task::spawn_blocking(move || {
        index.search(&SearchQuery {
            words: &words,
            language: params.language.as_deref(),
            tags: &tags,
            limit,
        })
    })
    .await
    .map_err(|_| ApiError::Internal)??;
    Ok(Json(SearchResponse { results }))
}

async fn get_entry(
    State(index): State<Index>,
    Query(params): Query<GetParams>,
) -> Result<Json<GetResponse>, ApiError> {
    let id = params.id;
    let lookup = id.clone();
    let record = tokio::task::spawn_blocking(move || index.code(&lookup))
        .await
        .map_err(|_| ApiError::Internal)??
        .ok_or(ApiError::NotFound)?;
    let prefix = pin::comment_prefix(&record.language).ok_or(ApiError::Internal)?;
    let pin = pin::pin(&id, &record.version, &record.code);
    Ok(Json(GetResponse {
        code: format!("{prefix} {pin}\n{}", record.code),
        id,
        version: record.version,
        language: record.language,
        pin,
    }))
}
