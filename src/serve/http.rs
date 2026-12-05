use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::index::{self, Index, IndexError, SearchHit, SearchQuery};
use super::pin;

pub fn router(index: Index) -> Router {
    Router::new()
        .route("/api/search", get(search))
        .route("/api/get", get(get_entry))
        .with_state(index)
}

const DEFAULT_LIMIT: usize = 10;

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
    NoSearchWords,
    NotFound,
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::NoSearchWords => (
                StatusCode::BAD_REQUEST,
                "the query has no letters or digits to search for",
            ),
            Self::NotFound => (StatusCode::NOT_FOUND, "no entry with that id"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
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
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT);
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
