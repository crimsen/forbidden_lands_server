//! Fehler der HTTP-Schnittstelle mit passender Antwort.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use sea_orm::DbErr;
use serde_json::{json, Value};

/// Fehler mit einer direkt nutzbaren JSON-Antwort.
pub enum ApiError {
    Unauthorized,
    NotFound,
    BadRequest(String),
    /// 409 mit dem aktuellen Serverstand (Charakter oder Bild).
    Conflict(Value),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            ApiError::Unauthorized => {
                (StatusCode::UNAUTHORIZED, json!({ "error": "Nicht angemeldet." }))
            }
            ApiError::NotFound => {
                (StatusCode::NOT_FOUND, json!({ "error": "Nicht gefunden." }))
            }
            ApiError::BadRequest(message) => {
                (StatusCode::BAD_REQUEST, json!({ "error": message }))
            }
            ApiError::Conflict(state) => (StatusCode::CONFLICT, state),
            ApiError::Internal(message) => {
                // Details nur ins Log, nicht an den Client.
                tracing::error!("interner Fehler: {message}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "Interner Fehler." }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

impl From<String> for ApiError {
    fn from(message: String) -> Self {
        ApiError::Internal(message)
    }
}

impl From<DbErr> for ApiError {
    fn from(error: DbErr) -> Self {
        ApiError::Internal(error.to_string())
    }
}
