//! Charakter-Sync: Zustand und Bild, mit optimistischer Nebenläufigkeit.

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};

use crate::api::auth::Player;
use crate::api::error::ApiError;
use crate::api::AppState;
use crate::db::entity::{character, character_picture};
use crate::db::{self, WriteOutcome};
use crate::model::{
    CharacterRecord, CharacterSummary, CharacterUpload, PictureRecord,
    PictureUpload, RevResponse,
};

/// Maximalgröße des Charakterzustands (wie die Bridge: 256 KiB).
const MAX_PAYLOAD_BYTES: usize = 256 * 1024;
/// Maximalgröße des Bildes (Data-URL).
const MAX_PICTURE_BYTES: usize = 8 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/characters", get(list))
        .route("/v1/characters/{id}", get(get_one).put(put_one))
        .route(
            "/v1/characters/{id}/picture",
            get(get_picture).put(put_picture),
        )
}

async fn list(
    State(state): State<AppState>,
    Player(player): Player,
) -> Result<Json<Vec<CharacterSummary>>, ApiError> {
    let rows = db::list_characters(&state.db, player.id).await?;
    let pictures = db::picture_revisions(&state.db, player.id).await?;
    Ok(Json(
        rows.into_iter()
            .map(|model| {
                let picture_rev = pictures.get(&model.character_id).copied();
                summary(model, picture_rev)
            })
            .collect(),
    ))
}

async fn get_one(
    State(state): State<AppState>,
    Player(player): Player,
    Path(character_id): Path<String>,
) -> Result<Json<CharacterRecord>, ApiError> {
    validate_character_id(&character_id)?;
    let model = db::find_character(&state.db, player.id, &character_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(record(model)))
}

async fn put_one(
    State(state): State<AppState>,
    Player(player): Player,
    Path(character_id): Path<String>,
    Json(upload): Json<CharacterUpload>,
) -> Result<Json<RevResponse>, ApiError> {
    validate_character_id(&character_id)?;
    if upload.payload.len() > MAX_PAYLOAD_BYTES {
        return Err(ApiError::BadRequest(
            "Charakterzustand zu groß.".to_string(),
        ));
    }

    let outcome = db::save_character(
        &state.db,
        player.id,
        &character_id,
        &upload.name,
        upload.base_rev,
        upload.deleted,
        &upload.payload,
    )
    .await?;

    match outcome {
        WriteOutcome::Saved(model) => Ok(Json(RevResponse { rev: model.rev })),
        WriteOutcome::Conflict(model) => Err(conflict(record(model))),
    }
}

async fn get_picture(
    State(state): State<AppState>,
    Player(player): Player,
    Path(character_id): Path<String>,
) -> Result<Json<PictureRecord>, ApiError> {
    validate_character_id(&character_id)?;
    let model = db::find_picture(&state.db, player.id, &character_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(picture_record(model)))
}

async fn put_picture(
    State(state): State<AppState>,
    Player(player): Player,
    Path(character_id): Path<String>,
    Json(upload): Json<PictureUpload>,
) -> Result<Json<RevResponse>, ApiError> {
    validate_character_id(&character_id)?;
    if upload.picture.len() > MAX_PICTURE_BYTES {
        return Err(ApiError::BadRequest("Bild zu groß.".to_string()));
    }

    let outcome = db::save_picture(
        &state.db,
        player.id,
        &character_id,
        upload.base_rev,
        &upload.picture,
    )
    .await?;

    match outcome {
        WriteOutcome::Saved(model) => Ok(Json(RevResponse { rev: model.rev })),
        WriteOutcome::Conflict(model) => {
            Err(conflict(picture_record(model)))
        }
    }
}

/// Prüft die ID auf UUID-Form. Der eigentliche Schutz bleibt das Binding.
fn validate_character_id(character_id: &str) -> Result<(), ApiError> {
    uuid::Uuid::parse_str(character_id)
        .map(|_| ())
        .map_err(|_| ApiError::BadRequest("Ungültige Charakter-ID.".to_string()))
}

fn summary(
    model: character::Model,
    picture_rev: Option<i64>,
) -> CharacterSummary {
    CharacterSummary {
        id: model.character_id,
        name: model.name,
        rev: model.rev,
        updated_at: model.updated_at,
        deleted: model.deleted,
        picture_rev,
    }
}

fn record(model: character::Model) -> CharacterRecord {
    CharacterRecord {
        id: model.character_id,
        name: model.name,
        rev: model.rev,
        updated_at: model.updated_at,
        deleted: model.deleted,
        payload: model.payload,
    }
}

fn picture_record(model: character_picture::Model) -> PictureRecord {
    PictureRecord {
        rev: model.rev,
        updated_at: model.updated_at,
        picture: model.picture,
    }
}

/// Baut eine 409-Antwort aus einem serialisierbaren Serverstand.
fn conflict<T: serde::Serialize>(state: T) -> ApiError {
    ApiError::Conflict(serde_json::to_value(state).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_ids_must_be_uuids() {
        assert!(validate_character_id("7f8b6c1e-0000-4000-8000-000000000000").is_ok());
        assert!(validate_character_id("").is_err());
        assert!(validate_character_id("abc").is_err());
        // Kein Platz für Injection-Versuche: ungültige Form wird abgelehnt.
        assert!(validate_character_id("1' OR '1'='1").is_err());
    }
}
