//! Exact v1.6.0 persistence keys and non-destructive migration.
//!
//! The Tauri build kept guest preferences/library in WebKit localStorage under
//! `aurora-settings` and `aurora-library-v1` (zustand persist JSON envelopes).
//! The native build stores the same envelopes in the existing SQLite `meta`
//! table, importing the legacy WebKit values once when present. The invented
//! `native-local` user row and `native-preferences.json` sidecar are never
//! written again; any existing copy is read once as a migration source.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::backend::database::Db;
use crate::backend::models::library::Playlist;
use crate::backend::models::track::Track;
use crate::error::AppResult;
use crate::settings::AppSettings;
use crate::theme::{ThemeId, UiMode};

pub const SETTINGS_KEY: &str = "aurora-settings";
pub const LIBRARY_KEY: &str = "aurora-library-v1";
pub const CHANGELOG_CACHE_KEY: &str = "aurora-changelog-cache-v1";
const LEGACY_USER: &str = "native-local";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStore {
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub current_track: Option<Track>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default = "default_repeat")]
    pub repeat_mode: String,
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub library_updated_at: i64,
    #[serde(default)]
    pub queue_playlist_id: Option<String>,
    #[serde(default)]
    pub queue: Vec<serde_json::Value>,
    #[serde(default)]
    pub play_order: Vec<serde_json::Value>,
    #[serde(default)]
    pub current_entry_id: Option<String>,
}

impl Default for LibraryStore {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            playlists: Vec::new(),
            current_track: None,
            volume: 0.8,
            shuffle: false,
            repeat_mode: "off".to_string(),
            owner_id: None,
            library_updated_at: 0,
            queue_playlist_id: None,
            queue: Vec::new(),
            play_order: Vec::new(),
            current_entry_id: None,
        }
    }
}

fn default_volume() -> f32 {
    0.8
}
fn default_repeat() -> String {
    "off".to_string()
}

#[derive(Debug, Deserialize)]
struct Envelope<T> {
    state: T,
}

fn decode_webkit_blob(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xff, 0xfe]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.len() >= 2 && bytes.len() % 2 == 0 && bytes[1] == 0 {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let text = String::from_utf8_lossy(bytes).to_string();
    text.trim_end_matches('\0').to_string()
}

fn legacy_localstorage_paths() -> Vec<PathBuf> {
    let Some(data) = dirs::data_dir() else {
        return Vec::new();
    };
    vec![
        data.join("app.auroramp.desktop")
            .join("localstorage")
            .join("tauri_localhost_0.localstorage"),
        data.join("app.auroramp.desktop")
            .join("localstorage")
            .join("http_localhost_5173.localstorage"),
    ]
}

/// Reads a key from the v1.6.0 WebKit localStorage SQLite files (read-only).
pub async fn read_webkit_localstorage(key: &str) -> Option<String> {
    for path in legacy_localstorage_paths() {
        if !path.is_file() {
            continue;
        }
        let url = format!("sqlite://{}?mode=ro", path.to_string_lossy());
        let pool = match sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
        {
            Ok(pool) => pool,
            Err(error) => {
                eprintln!("AuroraMP: could not open legacy localstorage {}: {error}", path.display());
                continue;
            }
        };
        let row: Result<Option<(Vec<u8>,)>, _> = sqlx::query_as(
            "SELECT CAST(value AS BLOB) FROM ItemTable WHERE key = ? LIMIT 1",
        )
        .bind(key)
        .fetch_optional(&pool)
        .await;
        pool.close().await;
        match row {
            Ok(Some((bytes,))) => return Some(decode_webkit_blob(&bytes)),
            Ok(None) => {}
            Err(error) => eprintln!(
                "AuroraMP: could not read legacy localstorage {} ({key}): {error}",
                path.display()
            ),
        }
    }
    None
}

async fn meta_raw(db: &Db, key: &str) -> Option<serde_json::Value> {
    let raw = db.get_meta(key).await.ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

async fn write_meta_envelope<T: Serialize>(db: &Db, key: &str, state: &T) -> AppResult<()> {
    let envelope = serde_json::json!({ "state": state, "version": 0 });
    db.set_meta(key, &serde_json::to_string(&envelope)?).await
}

pub async fn migrate_legacy_sources(db: &Db, paths: &crate::backend::storage::paths::AppPaths) {
    // 1. Import v1.6.0 WebKit localStorage keys once (non-destructive).
    for key in [SETTINGS_KEY, LIBRARY_KEY] {
        if db.get_meta(key).await.ok().flatten().is_some() {
            continue;
        }
        if let Some(raw) = read_webkit_localstorage(key).await {
            if serde_json::from_str::<serde_json::Value>(&raw).is_ok() {
                if let Err(error) = db.set_meta(key, &raw).await {
                    eprintln!("AuroraMP: could not import legacy {key}: {error}");
                }
            }
        }
    }

    // 2. Migrate the previous native-local SQLite library row if no native key exists yet.
    if db.get_meta(LIBRARY_KEY).await.ok().flatten().is_none() {
        if let Ok(payload) = db.get_library(LEGACY_USER).await {
            if !payload.tracks.is_empty() || !payload.playlists.is_empty() {
                let store = LibraryStore {
                    tracks: payload.tracks,
                    playlists: payload.playlists,
                    library_updated_at: payload.updated_at,
                    ..LibraryStore::default()
                };
                let _ = write_meta_envelope(db, LIBRARY_KEY, &store).await;
            }
        }
    }

    // 3. Read the old native-preferences.json sidecar once if settings were absent.
    if db.get_meta(SETTINGS_KEY).await.ok().flatten().is_none() {
        let sidecar = paths.data_dir.join("native-preferences.json");
        if let Ok(raw) = std::fs::read_to_string(&sidecar) {
            if let Ok(legacy) = serde_json::from_str::<serde_json::Value>(&raw) {
                let mut settings = AppSettings::default();
                if let Some(mode) = legacy.get("ui_mode").and_then(|v| v.as_str()) {
                    settings.ui_mode = UiMode::normalize(mode);
                }
                if let Some(theme) = legacy.get("theme").and_then(|v| v.as_str()) {
                    settings.apply_theme(ThemeId::from_name(theme));
                }
                settings.normalize();
                let _ = write_meta_envelope(db, SETTINGS_KEY, &settings).await;
            }
        }
    }
}

pub async fn load_settings(db: &Db) -> AppSettings {
    let Some(value) = meta_raw(db, SETTINGS_KEY).await else {
        return AppSettings::default();
    };
    let mut settings = serde_json::from_value::<Envelope<AppSettings>>(value)
        .map(|envelope| envelope.state)
        .unwrap_or_default();
    settings.normalize();
    settings
}

pub async fn save_settings(db: &Db, settings: &AppSettings) -> AppResult<()> {
    write_meta_envelope(db, SETTINGS_KEY, settings).await
}

pub async fn load_library(db: &Db) -> LibraryStore {
    let Some(value) = meta_raw(db, LIBRARY_KEY).await else {
        return LibraryStore::default();
    };
    let mut store = serde_json::from_value::<Envelope<LibraryStore>>(value)
        .map(|envelope| envelope.state)
        .unwrap_or_default();
    for playlist in &mut store.playlists {
        playlist.normalize_entries();
    }
    store.volume = if store.volume.is_finite() {
        store.volume.clamp(0.0, 1.0)
    } else {
        0.8
    };
    store
}

pub async fn save_library(db: &Db, store: &LibraryStore) -> AppResult<()> {
    write_meta_envelope(db, LIBRARY_KEY, store).await
}

pub async fn read_changelog_cache(db: &Db) -> Option<serde_json::Value> {
    meta_raw(db, CHANGELOG_CACHE_KEY).await
}

pub async fn write_changelog_cache(db: &Db, value: &serde_json::Value) {
    let _ = db.set_meta(CHANGELOG_CACHE_KEY, &value.to_string()).await;
}


const LYRICS_CACHE_PREFIX: &str = "aurora_lyrics_v2:";
const LYRICS_CACHE_INDEX_KEY: &str = "aurora_lyrics_v2:__index__";

pub async fn read_lyrics_cache(db: &Db, key: &str) -> Option<serde_json::Value> {
    let raw = db
        .get_meta(&format!("{LYRICS_CACHE_PREFIX}{key}"))
        .await
        .ok()
        .flatten()?;
    serde_json::from_str(&raw).ok()
}

pub async fn write_lyrics_cache(db: &Db, key: &str, value: &serde_json::Value) {
    let meta_key = format!("{LYRICS_CACHE_PREFIX}{key}");
    if db.set_meta(&meta_key, &value.to_string()).await.is_err() {
        return;
    }
    let mut index: Vec<String> = db
        .get_meta(LYRICS_CACHE_INDEX_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    index.retain(|item| item != key);
    index.push(key.to_string());
    while index.len() > 12 {
        let oldest = index.remove(0);
        let _ = db
            .set_meta(&format!("{LYRICS_CACHE_PREFIX}{oldest}"), "")
            .await;
    }
    let _ = db
        .set_meta(LYRICS_CACHE_INDEX_KEY, &serde_json::to_string(&index).unwrap_or_default())
        .await;
}

pub fn is_webkit_available() -> bool {
    legacy_localstorage_paths().iter().any(|path| path.exists())
}

#[allow(dead_code)]
pub fn path_exists(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_webkit_utf16le_localstorage_values() {
        let text = r#"{"state":{"theme":"cool"}}"#;
        let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode_webkit_blob(&bytes), text);
        assert_eq!(decode_webkit_blob(br#"{"state":{}}"#), r#"{"state":{}}"#);
    }

    #[test]
    fn settings_and_library_envelopes_round_trip() {
        let settings = AppSettings::default();
        let envelope = serde_json::json!({"state": settings, "version": 0});
        let parsed: Envelope<AppSettings> = serde_json::from_value(envelope).unwrap();
        assert_eq!(parsed.state.theme, ThemeId::Green);
        let store = LibraryStore::default();
        let envelope = serde_json::json!({"state": store, "version": 0});
        let parsed: Envelope<LibraryStore> = serde_json::from_value(envelope).unwrap();
        assert!(parsed.state.tracks.is_empty());
        assert_eq!(parsed.state.volume, 0.8);
    }
}
