//! Native port of the `download_track` media command. Downloads external audio
//! into the managed downloads directory and returns the library `Track`.

use std::path::Path;

use crate::backend::database::now_ms;
use crate::backend::error::{AppError, AppResult};
use crate::backend::media::mime::legacy_track_url;
use crate::backend::media::ytdlp;
use crate::backend::models::track::Track;
use crate::backend::networking::youtube::{clean_artist_name, clean_track_title};
use crate::backend::networking::ytmusic;
use crate::backend::storage::paths::AppPaths;

pub fn safe_video_id(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
        .take(32)
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub async fn download_track(
    paths: &AppPaths,
    track_id: &str,
    title: &str,
    author: &str,
    album: Option<&str>,
    duration: Option<u64>,
    thumbnail: Option<&str>,
) -> AppResult<Track> {
    let id = safe_video_id(track_id);
    if id.is_empty() {
        return Err(AppError::bad_request("Invalid id"));
    }
    let cached = ytdlp::cached_audio(paths, &id).is_some();
    let absolute = ytdlp::download_audio(paths, &id)
        .await
        .map_err(|error| {
            let hint = if error.message.contains("Sign in to confirm") {
                " YouTube is asking for a sign-in/bot check. Export cookies and set AURORA_YTDLP_COOKIES to a cookies.txt file."
            } else if error.message.contains("ffmpeg") {
                " ffmpeg is required to convert audio to MP3. Install ffmpeg and restart Aurora."
            } else {
                ""
            };
            AppError::internal(format!("{}{hint}", error.message))
        })?;
    let file_name = absolute
        .file_name()
        .and_then(|value| value.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{id}.mp3"));
    let url = legacy_track_url("downloads", &file_name);
    let fallback_artist = clean_artist_name(author, "Unknown artist");
    let fallback_title = clean_track_title(title, &fallback_artist);
    let music = if !cached || title.trim().is_empty() {
        ytmusic::get_ytmusic_track(&id).await
    } else {
        None
    };
    let resolved_title = music
        .as_ref()
        .map(|item| item.title.clone())
        .unwrap_or(fallback_title);
    let resolved_artist = music
        .as_ref()
        .map(|item| item.artist.clone())
        .unwrap_or(fallback_artist);
    let resolved_album = album
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| music.as_ref().and_then(|item| item.album.clone()));
    let resolved_duration = music
        .as_ref()
        .map(|item| item.duration)
        .filter(|value| *value > 0)
        .unwrap_or_else(|| duration.unwrap_or(0));
    let resolved_thumbnail = music
        .as_ref()
        .map(|item| item.thumbnail.clone())
        .filter(|value| !value.is_empty())
        .or_else(|| thumbnail.map(str::to_string))
        .unwrap_or_default();
    Ok(Track {
        id,
        title: resolved_title.chars().take(500).collect(),
        author: resolved_artist.chars().take(300).collect(),
        album: resolved_album.map(|value| value.chars().take(300).collect()),
        duration: resolved_duration,
        thumbnail: resolved_thumbnail.chars().take(4096).collect(),
        url,
        file_path: Some(absolute.to_string_lossy().to_string()),
        source: "youtube".to_string(),
        cloud_url: None,
        external_uri: None,
        file_size: std::fs::metadata(Path::new(&absolute)).ok().map(|meta| meta.len()),
        uploaded_at: Some(now_ms()),
    })
}
