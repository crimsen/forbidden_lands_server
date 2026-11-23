//! DTOs der HTTP-Schnittstelle (JSON, camelCase wie in der App).

use serde::{Deserialize, Serialize};

/// Kurzeintrag der Charakterliste (ohne Zustand und Bild).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterSummary {
    pub id: String,
    pub name: String,
    pub rev: i64,
    pub updated_at: i64,
    pub deleted: bool,
    /// Server-Revision des Bildes, `None` wenn keines vorhanden ist.
    pub picture_rev: Option<i64>,
}

/// Vollständiger Charakterzustand (ohne Bild).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterRecord {
    pub id: String,
    pub name: String,
    pub rev: i64,
    pub updated_at: i64,
    pub deleted: bool,
    pub payload: String,
}

/// Upload eines Charakterzustands.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterUpload {
    #[serde(default)]
    pub name: String,
    /// Revision, auf der die Änderung aufbaut; `0` legt neu an.
    #[serde(default)]
    pub base_rev: i64,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub payload: String,
}

/// Bild eines Charakters (Data-URL).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureRecord {
    pub rev: i64,
    pub updated_at: i64,
    pub picture: String,
}

/// Upload eines Bildes.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureUpload {
    #[serde(default)]
    pub base_rev: i64,
    pub picture: String,
}

/// Antwort auf einen erfolgreichen Upload.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevResponse {
    pub rev: i64,
}
