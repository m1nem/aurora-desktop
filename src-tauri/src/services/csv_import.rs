use std::collections::{HashMap, HashSet};

use crate::error::{AppError, AppResult};
use crate::media::ytdlp;
use crate::models::library::{
    CsvMatchOutcome, CsvMatchRequest, CsvPlaylistPreview, CsvPlaylistRow, CsvTrackMatch,
    LibraryPayload,
};
use crate::models::track::{SearchResult, Track};
use crate::networking::youtube::clean_track_title;
use crate::networking::ytmusic::{YtMusicTrack, search_ytmusic_tracks};
use crate::state::AppState;

const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
const MAX_ROWS: usize = 5000;
const SEARCH_LIMIT: usize = 24;
const MIN_MATCH_SCORE: f32 = 0.66;
const RANK_RELEVANCE_MARGIN: f32 = 0.01;

fn normalise_header(value: &str) -> String {
    let value = value.trim_start_matches('\u{feff}').trim().to_lowercase();
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect()
}

fn first_value(
    record: &csv::StringRecord,
    headers: &HashMap<String, usize>,
    keys: &[&str],
) -> String {
    for key in keys {
        if let Some(index) = headers.get(*key) {
            if let Some(value) = record.get(*index) {
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }
    String::new()
}

fn parse_number(value: &str) -> Option<f64> {
    let cleaned: String = value
        .trim()
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != ',')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    cleaned
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn duration_from_row(record: &csv::StringRecord, headers: &HashMap<String, usize>) -> u64 {
    for key in ["trackdurationms", "durationms"] {
        if let Some(value) = headers
            .get(key)
            .and_then(|index| record.get(*index))
            .and_then(parse_number)
        {
            return (value / 1000.0).round().max(1.0) as u64;
        }
    }
    for key in ["duration", "trackduration", "length"] {
        if let Some(value) = headers
            .get(key)
            .and_then(|index| record.get(*index))
            .and_then(parse_number)
        {
            return value.round().max(1.0) as u64;
        }
    }
    0
}

fn split_artists(raw: &str) -> Vec<String> {
    let mut artists: Vec<String> = Vec::new();
    for part in raw.split(';') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let value: String = trimmed.chars().take(300).collect();
        if !artists
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&value))
        {
            artists.push(value);
        }
    }
    artists
}

/// Parses an Exportify (or compatible) CSV without touching the library. The
/// frontend uses the returned rows to match, download and append playlist
/// entries in this exact order.
pub fn parse_playlist_csv(content: &str) -> AppResult<CsvPlaylistPreview> {
    if content.trim().is_empty() {
        return Err(AppError::bad_request(
            "Choose a non-empty CSV file to import.",
        ));
    }
    if content.len() > MAX_FILE_BYTES {
        return Err(AppError::too_large(
            "The CSV file must be smaller than 8 MB.",
        ));
    }

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(content.as_bytes());

    let raw_headers = reader
        .headers()
        .map_err(|error| AppError::bad_request(format!("Could not parse the CSV file: {error}")))?
        .clone();

    let mut headers: HashMap<String, usize> = HashMap::new();
    for (index, header) in raw_headers.iter().enumerate() {
        headers.entry(normalise_header(header)).or_insert(index);
    }

    if headers.is_empty()
        || (!headers.contains_key("trackname")
            && !headers.contains_key("title")
            && !headers.contains_key("name"))
    {
        return Err(AppError::bad_request(
            "This does not look like an Exportify CSV. Expected a \"Track Name\" column.",
        ));
    }

    let mut rows: Vec<CsvPlaylistRow> = Vec::new();
    let mut total_rows = 0usize;
    let mut skipped = 0usize;

    for record in reader.records() {
        total_rows += 1;
        if total_rows > MAX_ROWS {
            return Err(AppError::too_large(format!(
                "A playlist can contain at most {MAX_ROWS} tracks."
            )));
        }
        let record = match record {
            Ok(record) => record,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        let title = first_value(&record, &headers, &["trackname", "title", "name"]);
        if title.is_empty() {
            skipped += 1;
            continue;
        }

        let artist_raw = first_value(
            &record,
            &headers,
            &[
                "artistnames",
                "artistname",
                "artists",
                "artist",
                "albumartistnames",
            ],
        );
        let artists = split_artists(&artist_raw);
        let artist = if artists.is_empty() {
            "Unknown artist".to_string()
        } else {
            artists.join(", ")
        };
        let album = first_value(&record, &headers, &["albumname", "album"]);
        let track_uri = first_value(&record, &headers, &["trackuri", "uri", "trackurl"]);
        let isrc = first_value(&record, &headers, &["isrc"]);

        rows.push(CsvPlaylistRow {
            index: total_rows - 1,
            title: title.chars().take(500).collect(),
            artists,
            artist: artist.chars().take(300).collect(),
            album: if album.is_empty() {
                None
            } else {
                Some(album.chars().take(300).collect())
            },
            duration: duration_from_row(&record, &headers),
            track_uri: if track_uri.is_empty() {
                None
            } else {
                Some(track_uri.chars().take(2048).collect())
            },
            isrc: if isrc.is_empty() {
                None
            } else {
                Some(isrc.chars().take(64).collect())
            },
        });
    }

    if rows.is_empty() {
        return Err(AppError::bad_request(
            "No tracks with a name were found in this CSV file.",
        ));
    }

    Ok(CsvPlaylistPreview {
        rows,
        total_rows,
        skipped,
    })
}

fn normalize_text(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for ch in value.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() {
            output.push(ch);
        } else {
            output.push(' ');
        }
    }
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn compact(value: &str) -> String {
    normalize_text(value)
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

fn token_dice(left: &str, right: &str) -> f32 {
    let left = normalize_text(left);
    let right = normalize_text(right);
    let left_tokens: HashSet<&str> = left.split_whitespace().collect();
    let right_tokens: HashSet<&str> = right.split_whitespace().collect();
    if left_tokens.is_empty() && right_tokens.is_empty() {
        return 1.0;
    }
    if left_tokens.is_empty() || right_tokens.is_empty() {
        return 0.0;
    }
    let shared = left_tokens.intersection(&right_tokens).count();
    (2.0 * shared as f32) / (left_tokens.len() + right_tokens.len()) as f32
}

fn bigram_dice(left: &str, right: &str) -> f32 {
    let left: Vec<char> = compact(left).chars().collect();
    let right: Vec<char> = compact(right).chars().collect();
    if left.is_empty() && right.is_empty() {
        return 1.0;
    }
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    if left.len() == 1 || right.len() == 1 {
        return if left == right { 1.0 } else { 0.0 };
    }
    let left_bigrams: HashSet<(char, char)> =
        left.windows(2).map(|pair| (pair[0], pair[1])).collect();
    let right_bigrams: HashSet<(char, char)> =
        right.windows(2).map(|pair| (pair[0], pair[1])).collect();
    let shared = left_bigrams.intersection(&right_bigrams).count();
    (2.0 * shared as f32) / (left_bigrams.len() + right_bigrams.len()) as f32
}

fn text_similarity(request: &str, candidate: &str) -> f32 {
    let request_norm = normalize_text(request);
    let candidate_norm = normalize_text(candidate);
    if request_norm.is_empty() || candidate_norm.is_empty() {
        return 0.0;
    }
    if request_norm == candidate_norm {
        return 1.0;
    }

    let token_score = token_dice(&request_norm, &candidate_norm);
    let bigram_score = bigram_dice(&request_norm, &candidate_norm);
    let request_compact = compact(&request_norm);
    let candidate_compact = compact(&candidate_norm);
    let containment = if request_compact.chars().count() >= 4
        && candidate_compact.contains(&request_compact)
    {
        0.82 + 0.12
            * (request_compact.chars().count() as f32
                / candidate_compact.chars().count().max(1) as f32)
    } else if candidate_compact.chars().count() >= 4 && request_compact.contains(&candidate_compact)
    {
        0.82 + 0.12
            * (candidate_compact.chars().count() as f32
                / request_compact.chars().count().max(1) as f32)
    } else {
        0.0
    };

    token_score.max(bigram_score).max(containment).min(1.0)
}

fn artist_similarity(requested: &[String], candidate: &str) -> f32 {
    let requested: Vec<String> = requested
        .iter()
        .map(|artist| normalize_text(artist))
        .filter(|artist| !artist.is_empty())
        .collect();
    if requested.is_empty() {
        return 0.5;
    }
    let candidate_norm = normalize_text(candidate);
    if candidate_norm.is_empty() || candidate_norm == "unknown artist" {
        return 0.0;
    }

    let mut matched = 0.0f32;
    let mut any = false;
    for artist in &requested {
        if candidate_norm == *artist
            || candidate_norm.contains(artist.as_str())
            || artist.contains(candidate_norm.as_str())
        {
            matched += 1.0;
            any = true;
            continue;
        }
        let similarity =
            token_dice(artist, &candidate_norm).max(bigram_dice(artist, &candidate_norm));
        if similarity >= 0.55 {
            matched += similarity;
            any = true;
        } else {
            matched += similarity * 0.35;
        }
    }

    let fraction = (matched / requested.len() as f32).clamp(0.0, 1.0);
    if any {
        0.55 + 0.45 * fraction
    } else {
        fraction * 0.5
    }
}

/// Official soundtrack uploads are often published by the label or composer
/// rather than the artist credit used by Spotify, but the franchise/artist is
/// still present in the video title (for example "OMORI OST - 002 WHITE SPACE").
fn artist_context_score(request: &CsvMatchRequest, candidate: &YtMusicTrack) -> f32 {
    let candidate_text = format!(
        " {} ",
        normalize_text(&format!("{} {}", candidate.title, candidate.raw_title))
    );
    let official_hint = candidate_text.contains(" ost ")
        || candidate_text.contains(" soundtrack ")
        || candidate_text.contains(" official ");
    if !official_hint {
        return 0.0;
    }
    let mut score = 0.0f32;
    for artist in &request.artists {
        let normalized = normalize_text(artist);
        if normalized.chars().count() < 3 {
            continue;
        }
        if candidate_text.contains(&format!(" {normalized} ")) {
            score = score.max(0.78);
        }
    }
    score
}

fn duration_score(expected: u64, candidate: u64) -> f32 {
    if expected == 0 || candidate == 0 {
        return 0.5;
    }
    let difference = expected.abs_diff(candidate);
    match difference {
        0..=2 => 1.0,
        3..=5 => 0.92,
        6..=10 => 0.78,
        11..=20 => 0.5,
        21..=40 => 0.18,
        _ => 0.0,
    }
}

fn album_similarity(requested: Option<&str>, candidate: Option<&str>) -> f32 {
    let (Some(requested), Some(candidate)) = (requested, candidate) else {
        return 0.0;
    };
    if requested.trim().is_empty() || candidate.trim().is_empty() {
        return 0.0;
    }
    let left = normalize_text(requested);
    let right = normalize_text(candidate);
    if left == right {
        return 1.0;
    }
    token_dice(&left, &right).max(bigram_dice(&left, &right))
}

fn contains_marker(text: &str, marker: &str) -> bool {
    let padded = format!(" {} ", normalize_text(text));
    padded.contains(&format!(" {} ", marker))
}

fn extract_qualifiers(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for ch in value.chars() {
        match ch {
            '(' | '[' | '{' => {
                if depth > 0 {
                    current.push(ch);
                }
                depth += 1;
            }
            ')' | ']' | '}' => {
                if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        let normalized = normalize_text(&current);
                        if !normalized.is_empty() {
                            parts.push(normalized);
                        }
                        current.clear();
                    } else {
                        current.push(ch);
                    }
                }
            }
            _ => {
                if depth > 0 {
                    current.push(ch);
                }
            }
        }
    }
    parts
}

fn qualifier_mismatch_penalty(request_title: &str, candidate_title: &str) -> f32 {
    let requested = extract_qualifiers(request_title);
    if requested.is_empty() {
        return 0.0;
    }
    let candidate = extract_qualifiers(candidate_title);
    if candidate.is_empty() {
        return 0.0;
    }
    let mismatches = requested
        .iter()
        .filter(|requested_part| {
            !candidate.iter().any(|candidate_part| {
                candidate_part.contains(requested_part.as_str())
                    || requested_part.contains(candidate_part.as_str())
                    || text_similarity(requested_part, candidate_part) >= 0.55
            })
        })
        .count();
    if mismatches == 0 {
        0.0
    } else {
        -0.45 * mismatches.min(2) as f32
    }
}

fn version_adjustment(request_raw: &str, candidate_raw: &str) -> f32 {
    // Alternate versions must beat a strong penalty unless the requested title
    // explicitly asks for the same version. Values are deliberately large
    // enough that a cover in first position cannot be accepted accidentally.
    const MARKERS: &[(&str, f32)] = &[
        ("live", -0.42),
        ("cover", -0.62),
        ("karaoke", -0.62),
        ("nightcore", -0.62),
        ("slowed", -0.62),
        ("sped up", -0.58),
        ("speed up", -0.58),
        ("spedup", -0.58),
        ("reverb", -0.38),
        ("remix", -0.5),
        ("instrumental", -0.5),
        ("acoustic", -0.42),
        ("extended", -0.28),
        ("demo", -0.32),
        ("tribute", -0.5),
        ("parody", -0.55),
        ("mashup", -0.5),
        ("piano", -0.38),
        ("orchestral", -0.4),
        ("orchestra", -0.4),
        ("tutorial", -0.5),
        ("music box", -0.55),
        ("ytpmv", -0.65),
        ("reversed", -0.6),
        ("reverse", -0.5),
        ("in-game", -0.5),
        ("in game", -0.5),
        ("midi", -0.6),
        ("metal", -0.45),
        ("beta", -0.45),
        ("blank space", -0.5),
        ("acapella", -0.42),
        ("a cappella", -0.42),
        ("unplugged", -0.34),
        ("concert", -0.32),
        ("8d", -0.42),
        ("lofi", -0.28),
        ("lo-fi", -0.28),
        ("rehearsal", -0.38),
        ("full song", -0.1),
    ];

    let mut adjustment = 0.0f32;
    for (marker, penalty) in MARKERS {
        let requested = contains_marker(request_raw, marker);
        let candidate = contains_marker(candidate_raw, marker);
        if candidate && !requested {
            adjustment += *penalty;
        } else if requested && candidate {
            adjustment += 0.05;
        } else if requested && !candidate {
            adjustment -= 0.05;
        }
    }

    let candidate_norm = format!(" {} ", normalize_text(candidate_raw));
    if candidate_norm.contains(" official audio") {
        adjustment += 0.04;
    } else if candidate_norm.contains(" official video") {
        adjustment += 0.01;
    }
    if candidate_norm.contains(" topic") {
        adjustment += 0.01;
    }
    adjustment
}

fn score_candidate(request: &CsvMatchRequest, candidate: &YtMusicTrack) -> Option<CsvTrackMatch> {
    let request_core = clean_track_title(
        request.title.trim(),
        request.artists.first().map(String::as_str).unwrap_or(""),
    );
    let cleaned_similarity = text_similarity(&request_core, &candidate.title);
    let raw_similarity = text_similarity(request.title.trim(), &candidate.raw_title) * 0.95;
    let title_score = cleaned_similarity.max(raw_similarity);
    let artist_score = artist_similarity(&request.artists, &candidate.artist)
        .max(artist_context_score(request, candidate));
    let duration_score = duration_score(request.duration, candidate.duration);

    if title_score < 0.55 {
        return None;
    }
    if !request.artists.is_empty() && artist_score < 0.3 {
        return None;
    }
    if request.duration > 0 && candidate.duration > 0 && duration_score <= 0.0 {
        return None;
    }

    let album_bonus = album_similarity(request.album.as_deref(), candidate.album.as_deref()) * 0.04;
    let soundtrack_bonus = if request
        .album
        .as_deref()
        .map(normalize_text)
        .is_some_and(|album| album.contains("soundtrack") || album.contains("ost"))
    {
        let context = format!(" {} ", normalize_text(&candidate.raw_title));
        if context.contains(" ost ") || context.contains(" soundtrack ") {
            0.06
        } else {
            0.0
        }
    } else {
        0.0
    };
    let request_context = format!(
        "{} {} {}",
        request.title.trim(),
        request.artists.join(" "),
        request.album.as_deref().unwrap_or("")
    );
    let candidate_context = format!(
        "{} {} {}",
        candidate.raw_title,
        candidate.artist,
        candidate.album.as_deref().unwrap_or("")
    );
    let raw_title_norm = normalize_text(&candidate.raw_title);
    let artist_prefix_bonus = if request.artists.iter().any(|artist| {
        let normalized = normalize_text(artist);
        !normalized.is_empty() && raw_title_norm.starts_with(&normalized)
    }) {
        0.02
    } else {
        0.0
    };
    let base = title_score * 0.58 + artist_score * 0.24 + duration_score * 0.18;
    let qualifier_penalty = qualifier_mismatch_penalty(request.title.trim(), &candidate.raw_title);
    let score = (base
        + version_adjustment(&request_context, &candidate_context)
        + album_bonus
        + soundtrack_bonus
        + artist_prefix_bonus
        + qualifier_penalty)
        .clamp(0.0, 1.2);
    if score < MIN_MATCH_SCORE {
        return None;
    }

    Some(CsvTrackMatch {
        track: SearchResult {
            id: candidate.video_id.clone(),
            title: candidate.title.clone(),
            raw_title: Some(candidate.raw_title.clone()),
            author: candidate.artist.clone(),
            album: candidate.album.clone(),
            duration: candidate.duration,
            thumbnail: candidate.thumbnail.clone(),
        },
        score,
        title_score,
        artist_score,
        duration_score,
    })
}

fn rank_candidates(
    request: &CsvMatchRequest,
    candidates: &[YtMusicTrack],
) -> Option<CsvTrackMatch> {
    let mut best: Option<CsvTrackMatch> = None;
    for candidate in candidates {
        let Some(matched) = score_candidate(request, candidate) else {
            continue;
        };
        let replace = match &best {
            None => true,
            Some(current) => matched.score > current.score + RANK_RELEVANCE_MARGIN,
        };
        if replace {
            best = Some(matched);
        }
    }
    best
}

fn candidate_from_search_result(result: SearchResult) -> YtMusicTrack {
    let SearchResult {
        id,
        title,
        raw_title,
        author,
        album,
        duration,
        thumbnail,
    } = result;
    YtMusicTrack {
        video_id: id,
        raw_title: raw_title.unwrap_or_else(|| title.clone()),
        title,
        artist: author,
        album,
        duration,
        thumbnail,
    }
}

fn build_search_query(request: &CsvMatchRequest) -> String {
    let artists: Vec<&str> = request
        .artists
        .iter()
        .map(|artist| artist.trim())
        .filter(|artist| !artist.is_empty())
        .collect();
    if artists.is_empty() {
        request.title.trim().to_string()
    } else {
        format!("{} {}", request.title.trim(), artists.join(" "))
    }
}

pub async fn match_csv_row(
    state: &AppState,
    request: &CsvMatchRequest,
) -> AppResult<CsvMatchOutcome> {
    if request.title.trim().is_empty() {
        return Err(AppError::bad_request("The CSV row has no track title."));
    }

    let query = build_search_query(request);
    let mut youtube_error = None;
    let candidates = match search_ytmusic_tracks(&query, SEARCH_LIMIT).await {
        Ok(value) => value,
        Err(error) => {
            youtube_error = Some(error);
            Vec::new()
        }
    };

    let mut matched = rank_candidates(request, &candidates);

    // Multi-artist credits can make the primary search too narrow. Retry with
    // the first credited artist, but still rank the requested full credit.
    if matched.is_none() && request.artists.len() > 1 {
        let mut fallback = request.clone();
        fallback.artists.truncate(1);
        let fallback_query = build_search_query(&fallback);
        if let Ok(fallback_candidates) = search_ytmusic_tracks(&fallback_query, SEARCH_LIMIT).await
        {
            matched = rank_candidates(request, &fallback_candidates);
        }
    }

    let mut fallback_error = None;
    if matched.is_none() {
        // YouTube Music's Songs filter can omit official soundtrack/video
        // uploads; search YouTube through the existing yt-dlp integration too.
        match ytdlp::search_fallback(&state.paths, &query, SEARCH_LIMIT).await {
            Ok(results) => {
                let fallback: Vec<YtMusicTrack> = results
                    .into_iter()
                    .map(candidate_from_search_result)
                    .collect();
                matched = rank_candidates(request, &fallback);
            }
            Err(error) => fallback_error = Some(error.message),
        }
    }

    if matched.is_none() {
        let mut details = Vec::new();
        if let Some(error) = youtube_error {
            details.push(format!("YouTube Music search failed: {error}"));
        }
        if let Some(error) = fallback_error {
            details.push(format!("yt-dlp fallback search failed: {error}"));
        }
        let reason = if details.is_empty() {
            if candidates.is_empty() {
                "No YouTube Music results were returned.".to_string()
            } else {
                "No result matched the title, artist and duration closely enough.".to_string()
            }
        } else {
            format!("No confident match. {}", details.join("; "))
        };
        return Ok(CsvMatchOutcome {
            matched: None,
            reason: Some(reason),
        });
    }

    Ok(CsvMatchOutcome {
        matched,
        reason: None,
    })
}

/// Builds a CSV export of every playlist in the library.
pub async fn export_playlist_csv(state: &AppState, user_id: &str) -> AppResult<(String, String)> {
    let db = state.db().await?;
    let library: LibraryPayload = db.get_library(user_id).await?;

    let mut writer = csv::Writer::from_writer(vec![]);
    writer
        .write_record([
            "Playlist",
            "Track Name",
            "Artist Name",
            "Album Name",
            "Duration (ms)",
            "Track URI",
        ])
        .map_err(|error| AppError::internal(error.to_string()))?;

    let tracks: HashMap<&str, &Track> = library
        .tracks
        .iter()
        .map(|track| (track.id.as_str(), track))
        .collect();

    for playlist in &library.playlists {
        for id in &playlist.track_ids {
            if let Some(track) = tracks.get(id.as_str()) {
                writer
                    .write_record([
                        playlist.name.as_str(),
                        track.title.as_str(),
                        track.author.as_str(),
                        track.album.as_deref().unwrap_or(""),
                        &(track.duration * 1000).to_string(),
                        track.external_uri.as_deref().unwrap_or(track.url.as_str()),
                    ])
                    .map_err(|error| AppError::internal(error.to_string()))?;
            }
        }
    }

    let bytes = writer
        .into_inner()
        .map_err(|error| AppError::internal(error.to_string()))?;
    let content =
        String::from_utf8(bytes).map_err(|error| AppError::internal(error.to_string()))?;

    // WebView file downloads are not portable across WebKitGTK/Tauri builds,
    // so the export is also written to an explicit file the user can open.
    let exports_dir = state.paths.data_dir.join("exports");
    std::fs::create_dir_all(&exports_dir)?;
    let file_path = exports_dir.join("aurora-playlists.csv");
    crate::storage::write_private(&file_path, content.as_bytes())?;

    Ok((content, file_path.to_string_lossy().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::user::UserRecord;
    use crate::state::AppState;

    fn test_state(name: &str) -> (AppState, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("aurora-csv-{name}-{}", uuid::Uuid::new_v4()));
        let paths = crate::storage::paths::AppPaths::from_root(root.clone()).expect("app paths");
        (AppState::new_for_tests(paths), root)
    }

    async fn seed_user(state: &AppState) {
        let db = state.db().await.unwrap();
        db.insert_user(&UserRecord {
            id: "usr-csv".to_string(),
            email: "csv@example.com".to_string(),
            username: "csvuser".to_string(),
            password_hash: "scrypt$16384$8$1$00$00".to_string(),
            created_at: 1,
            updated_at: 1,
            two_factor_enabled: false,
            two_factor_method: "totp".to_string(),
            totp_secret: None,
            pending_totp_secret: None,
            email_two_factor_enabled: false,
            two_factor_enabled_at: None,
            failed_attempts: 0,
            locked_until: 0,
            preferences_json: "{}".to_string(),
        })
        .await
        .unwrap();
    }

    fn candidate(
        id: &str,
        title: &str,
        raw_title: &str,
        artist: &str,
        album: Option<&str>,
        duration: u64,
    ) -> YtMusicTrack {
        YtMusicTrack {
            video_id: id.to_string(),
            title: title.to_string(),
            raw_title: raw_title.to_string(),
            artist: artist.to_string(),
            album: album.map(str::to_string),
            duration,
            thumbnail: String::new(),
        }
    }

    fn request(title: &str, artists: &[&str], duration: u64) -> CsvMatchRequest {
        CsvMatchRequest {
            title: title.to_string(),
            artists: artists.iter().map(|artist| artist.to_string()).collect(),
            duration,
            album: None,
        }
    }

    #[test]
    fn parses_quoted_unicode_and_multi_artist_rows_in_order() {
        let csv = "\u{feff}Track URI,ISRC,Track Name,Album Name,Artist Name(s),Duration (ms),Added At\n\
spotify:track:one,JP123,\"夜に駆ける\",\"Album, Deluxe\",\"YOASOBI; Artist B\",261000,2024-01-01T00:00:00Z\n\
spotify:track:two,,\"Song \"\"Quoted\"\"\",,Me & You,180000,2024-01-02T00:00:00Z\n\
spotify:track:one,JP123,\"夜に駆ける\",\"Album, Deluxe\",\"YOASOBI; Artist B\",261000,2024-01-01T00:00:00Z\n";

        let preview = parse_playlist_csv(csv).expect("parse");
        assert_eq!(preview.total_rows, 3);
        assert_eq!(preview.skipped, 0);
        assert_eq!(
            preview.rows.len(),
            3,
            "duplicate CSV rows must be preserved"
        );
        assert_eq!(preview.rows[0].title, "夜に駆ける");
        assert_eq!(preview.rows[0].artists, vec!["YOASOBI", "Artist B"]);
        assert_eq!(preview.rows[0].artist, "YOASOBI, Artist B");
        assert_eq!(preview.rows[0].duration, 261);
        assert_eq!(preview.rows[0].album.as_deref(), Some("Album, Deluxe"));
        assert_eq!(preview.rows[0].index, 0);
        assert_eq!(preview.rows[1].title, "Song \"Quoted\"");
        assert_eq!(preview.rows[1].index, 1);
        assert_eq!(preview.rows[2].index, 2);
        assert_eq!(
            preview.rows[2].track_uri.as_deref(),
            Some("spotify:track:one")
        );
    }

    #[test]
    fn parser_does_not_depend_on_column_order_or_missing_optional_columns() {
        let csv = "Artist Name(s),Track Name,Duration (ms)\n\
Artist A,Song A,200000\n\
Unknown,No Duration,\n";
        let preview = parse_playlist_csv(csv).expect("parse");
        assert_eq!(preview.rows.len(), 2);
        assert_eq!(preview.rows[0].artist, "Artist A");
        assert_eq!(preview.rows[0].duration, 200);
        assert_eq!(preview.rows[1].duration, 0);
        assert_eq!(preview.rows[1].album, None);
    }

    #[test]
    fn parses_exportify_audio_feature_columns_and_empty_trailing_fields() {
        let csv = "Track URI,ISRC,Track Name,Album Name,Artist Name(s),Release Date,Duration (ms),Popularity,Explicit,Added By,Added At,Genres,Record Label,Danceability,Energy,Key,Loudness,Mode,Speechiness,Acousticness,Instrumentalness,Liveness,Valence,Tempo,Time Signature\n\
spotify:track:6hWCUbrB0qxsu3AgI7v63i,TCAFJ2138415,\"Title\",\"Omori (Original Game Soundtrack), Pt.1\",\"Omori\",2020-12-25,37190,52,false,user,2021-08-21T14:37:32Z,\"\",\"OMORI\",0.441,0.034,0,-30.878,1,0.0436,0.996,0.739,0.259,0.289,65.648,4\n\
spotify:track:7j1hn5RT43rN8EKeGaan6T,TCAFJ2138603,\"It's Okay to Try Again...\",\"Omori (Original Game Soundtrack), Pt.1\",\"Omori\",2020-12-25,9920,0,false,user,2021-08-21T14:37:32Z,\"\",\"OMORI\",,,,,,,,,,,,\n";

        let preview = parse_playlist_csv(csv).expect("parse");
        assert_eq!(preview.total_rows, 2);
        assert_eq!(preview.rows[0].title, "Title");
        assert_eq!(preview.rows[0].artist, "Omori");
        assert_eq!(
            preview.rows[0].album.as_deref(),
            Some("Omori (Original Game Soundtrack), Pt.1")
        );
        assert_eq!(preview.rows[0].duration, 37);
        assert_eq!(preview.rows[1].title, "It's Okay to Try Again...");
        assert_eq!(preview.rows[1].duration, 10);
    }

    #[test]
    fn rejects_invalid_or_empty_csv() {
        assert!(parse_playlist_csv("").is_err());
        assert!(parse_playlist_csv("Foo,Bar\n1,2\n").is_err());
        assert!(parse_playlist_csv("Track Name\n\n").is_err());
    }

    #[test]
    fn ranks_official_original_above_cover_and_rejects_alternate_versions() {
        let req = request("Song A", &["Artist A"], 180);
        let cover = candidate("cover", "Song A", "Song A (Cover)", "Artist A", None, 180);
        let original = candidate(
            "original",
            "Song A",
            "Song A (Official Audio)",
            "Artist A",
            Some("Album A"),
            181,
        );
        let ranked = rank_candidates(&req, &[cover.clone(), original]).expect("match");
        assert_eq!(ranked.track.id, "original");
        assert!(ranked.title_score > 0.9);
        assert!(ranked.artist_score > 0.9);
        assert!(rank_candidates(&req, &[cover]).is_none());

        let slowed = candidate(
            "slowed",
            "Song A",
            "Song A (Slowed + Reverb)",
            "Artist A",
            None,
            180,
        );
        let live = candidate(
            "live",
            "Song A",
            "Song A (Live at the Arena)",
            "Artist A",
            None,
            180,
        );
        assert!(rank_candidates(&req, &[slowed]).is_none());
        assert!(rank_candidates(&req, &[live]).is_none());
    }

    #[test]
    fn matches_official_soundtrack_uploads_when_the_channel_is_the_label() {
        let req = request("White Space", &["Omori"], 42);
        let official = candidate(
            "official",
            "OMORI OST - 002 WHITE SPACE",
            "OMORI OST - 002 WHITE SPACE",
            "OMOCAT",
            None,
            42,
        );
        let tutorial = candidate(
            "tutorial",
            "OMORI OST - 002 WHITE SPACE",
            "OMORI OST - 002 WHITE SPACE (Piano Tutorial)",
            "Pianobin",
            None,
            42,
        );

        let ranked = rank_candidates(&req, &[tutorial.clone(), official])
            .expect("official soundtrack match");
        assert_eq!(ranked.track.id, "official");
        assert!(ranked.artist_score >= 0.75);
        assert!(rank_candidates(&req, &[tutorial]).is_none());

        let title_req = request("Title", &["Omori"], 37);
        let title_track = candidate(
            "title",
            "OMORI OST - 001 Title",
            "OMORI OST - 001 Title",
            "OMOCAT",
            None,
            38,
        );
        assert!(rank_candidates(&title_req, &[title_track]).is_some());

        let album_req = CsvMatchRequest {
            album: Some("Omori (Original Game Soundtrack), Pt.1".to_string()),
            ..request("Lost at a Sleepover", &["Omori"], 57)
        };
        let official = candidate(
            "official-lost",
            "OMORI OST - 003 Lost At A Sleepover",
            "OMORI OST - 003 Lost At A Sleepover",
            "OMOCAT",
            None,
            57,
        );
        let reupload = candidate(
            "reupload",
            "OMORI - Lost At A Sleepover",
            "OMORI - Lost At A Sleepover",
            "storm",
            None,
            57,
        );
        assert_eq!(
            rank_candidates(&album_req, &[reupload, official])
                .expect("official soundtrack preferred")
                .track
                .id,
            "official-lost"
        );

        let empty_req = CsvMatchRequest {
            album: Some("Omori (Original Game Soundtrack), Pt.1".to_string()),
            ..request("A Home for Flowers (Empty)", &["Omori"], 77)
        };
        let wrong_variant = candidate(
            "wilted",
            "OMORI The Dreamer OST - 006 A Home for Flowers",
            "OMORI The Dreamer OST - 006 A Home for Flowers (Wilted)",
            "OMORI The Dreamer OST",
            None,
            77,
        );
        assert!(rank_candidates(&empty_req, &[wrong_variant]).is_none());
    }

    #[test]
    fn rejects_cover_uploads_that_only_mention_the_artist_in_the_title() {
        let req = CsvMatchRequest {
            album: Some("Omori (Original Game Soundtrack), Pt.1".to_string()),
            ..request("Spaces Inbetween.", &["Omori"], 59)
        };
        let cover = candidate(
            "cover",
            "Spaces In-between",
            "Spaces In-between (from \"Omori\")",
            "The Harmonicist",
            None,
            59,
        );
        assert!(rank_candidates(&req, &[cover]).is_none());
    }

    #[test]
    fn accepts_requested_live_version_and_rejects_wrong_artist_and_unrelated_song() {
        let live_request = request("Song A (Live)", &["Artist A"], 180);
        let live = candidate(
            "live",
            "Song A",
            "Song A (Live at the Arena)",
            "Artist A",
            None,
            180,
        );
        assert_eq!(
            rank_candidates(&live_request, &[live])
                .expect("requested live version")
                .track
                .id,
            "live"
        );

        let req = request("Song A", &["Artist A"], 180);
        let wrong_artist = candidate("wrong", "Song A", "Song A", "Someone Else", None, 180);
        assert!(rank_candidates(&req, &[wrong_artist]).is_none());

        let unrelated = candidate(
            "unrelated",
            "Different Song",
            "Different Song",
            "Artist A",
            None,
            180,
        );
        assert!(rank_candidates(&req, &[unrelated]).is_none());
    }

    #[test]
    fn uses_duration_and_unicode_title_matching() {
        let req = request("夜に駆ける", &["YOASOBI"], 261);
        let close = candidate(
            "close",
            "夜に駆ける",
            "夜に駆ける",
            "YOASOBI",
            Some("THE BOOK"),
            262,
        );
        let wrong_length = candidate(
            "long",
            "夜に駆ける",
            "夜に駆ける",
            "YOASOBI",
            Some("THE BOOK"),
            400,
        );
        assert_eq!(
            rank_candidates(&req, &[wrong_length.clone(), close])
                .expect("match")
                .track
                .id,
            "close"
        );
        assert!(rank_candidates(&req, &[wrong_length]).is_none());
    }

    #[test]
    fn artist_compatibility_handles_multiple_artists() {
        let req = request("Song A", &["Artist A", "Artist B"], 180);
        let both = candidate("both", "Song A", "Song A", "Artist A, Artist B", None, 180);
        let one = candidate("one", "Song A", "Song A", "Artist A", None, 180);
        assert_eq!(
            rank_candidates(&req, &[both, one]).expect("match").track.id,
            "both"
        );
    }

    #[test]
    fn builds_artist_and_title_search_query() {
        assert_eq!(
            build_search_query(&request("Song A", &["Artist A", "Artist B"], 0)),
            "Song A Artist A Artist B"
        );
        assert_eq!(build_search_query(&request("Song A", &[], 0)), "Song A");
    }

    #[test]
    fn fallback_results_keep_the_raw_title_for_version_matching() {
        let candidate = candidate_from_search_result(SearchResult {
            id: "abc12345678".to_string(),
            title: "OMORI OST - 013 A Home For Flowers".to_string(),
            raw_title: Some("OMORI OST - 013 A Home For Flowers (Tulip)".to_string()),
            author: "OMOCAT".to_string(),
            album: None,
            duration: 93,
            thumbnail: String::new(),
        });
        assert_eq!(candidate.title, "OMORI OST - 013 A Home For Flowers");
        assert_eq!(
            candidate.raw_title,
            "OMORI OST - 013 A Home For Flowers (Tulip)"
        );
    }

    #[tokio::test]
    async fn export_keeps_playlist_entry_order() {
        let (state, root) = test_state("export");
        seed_user(&state).await;
        let db = state.db().await.unwrap();
        db.save_library(
            "usr-csv",
            &[
                Track {
                    id: "t1".into(),
                    title: "One".into(),
                    author: "Artist".into(),
                    album: None,
                    duration: 120,
                    thumbnail: String::new(),
                    url: "/api/media/downloads/t1.mp3".into(),
                    file_path: None,
                    source: "youtube".into(),
                    cloud_url: None,
                    external_uri: None,
                    file_size: None,
                    uploaded_at: Some(1),
                },
                Track {
                    id: "t2".into(),
                    title: "Two".into(),
                    author: "Artist".into(),
                    album: None,
                    duration: 120,
                    thumbnail: String::new(),
                    url: "/api/media/downloads/t2.mp3".into(),
                    file_path: None,
                    source: "youtube".into(),
                    cloud_url: None,
                    external_uri: None,
                    file_size: None,
                    uploaded_at: Some(1),
                },
            ],
            &[crate::models::library::Playlist {
                id: "pl".into(),
                name: "Order".into(),
                track_ids: vec!["t2".into(), "t1".into(), "t2".into()],
                entry_ids: vec!["e2".into(), "e1".into(), "e3".into()],
                created_at: 1,
            }],
            1,
        )
        .await
        .unwrap();

        let (content, path) = export_playlist_csv(&state, "usr-csv")
            .await
            .expect("export");
        let rows: Vec<&str> = content.lines().collect();
        assert_eq!(rows.len(), 4);
        assert!(rows[1].contains(",Two,"));
        assert!(rows[2].contains(",One,"));
        assert!(rows[3].contains(",Two,"));
        assert!(std::path::Path::new(&path).is_file());
        db.pool.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }
}
