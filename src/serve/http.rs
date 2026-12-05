use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::index::{Index, IndexError};
use super::pin;

pub fn router(index: Index) -> Router {
    Router::new()
        .route("/api/get", get(get_entry))
        .with_state(index)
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
    NotFound,
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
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
