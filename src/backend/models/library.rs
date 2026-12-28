use serde::{Deserialize, Serialize};

use super::track::{SearchResult, Track};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    /// Ordered references to library tracks. The same library track may appear
    /// more than once (for example when a CSV playlist repeats a song).
    pub track_ids: Vec<String>,
    /// Stable per-entry identity, parallel to `track_ids`. A library track id
    /// and a playlist entry id are deliberately different things.
    #[serde(default)]
    pub entry_ids: Vec<String>,
    pub created_at: i64,
}

impl Playlist {
    /// Repairs legacy or partially synchronized playlists so every track entry
    /// has a stable, unique id. Missing ids are derived deterministically from
    /// the playlist, position and track so two devices migrating the same
    /// legacy playlist agree without requiring a random value.
    pub fn normalize_entries(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let mut entry_ids = Vec::with_capacity(self.track_ids.len());
        for (index, track_id) in self.track_ids.iter().enumerate() {
            let mut candidate = self
                .entry_ids
                .get(index)
                .map(|value| value.trim().chars().take(128).collect::<String>())
                .unwrap_or_default();
            if candidate.is_empty() || !seen.insert(candidate.clone()) {
                let mut salt = 0usize;
                loop {
                    candidate = stable_entry_id(&self.id, index, track_id, salt);
                    if seen.insert(candidate.clone()) {
                        break;
                    }
                    salt += 1;
                }
            }
            entry_ids.push(candidate);
        }
        self.entry_ids = entry_ids;
    }
}

/// FNV-1a based id generation. Mirrored in the frontend migration so a
/// playlist that has never been normalized on either side still converges.
fn stable_entry_id(playlist_id: &str, index: usize, track_id: &str, salt: usize) -> String {
    let mut hash: u32 = 2_166_136_261;
    for byte in playlist_id
        .bytes()
        .chain([0x1f])
        .chain(index.to_string().bytes())
        .chain([0x1f])
        .chain(salt.to_string().bytes())
        .chain([0x1f])
        .chain(track_id.bytes())
    {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    format!("e{hash:08x}-{index}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPayload {
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverResult {
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub added: usize,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvPlaylistRow {
    /// Zero-based original position in the CSV (BOM/header excluded). Used to
    /// preserve the playlist order regardless of download completion order.
    pub index: usize,
    pub title: String,
    pub artists: Vec<String>,
    /// Human-readable artist label (the CSV field, normalized for display).
    pub artist: String,
    pub album: Option<String>,
    /// Seconds, or 0 when the CSV did not provide a usable duration.
    pub duration: u64,
    pub track_uri: Option<String>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvPlaylistPreview {
    pub rows: Vec<CsvPlaylistRow>,
    pub total_rows: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvMatchRequest {
    pub title: String,
    pub artists: Vec<String>,
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub album: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvTrackMatch {
    pub track: SearchResult,
    pub score: f32,
    pub title_score: f32,
    pub artist_score: f32,
    pub duration_score: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvMatchOutcome {
    pub matched: Option<CsvTrackMatch>,
    pub reason: Option<String>,
}
