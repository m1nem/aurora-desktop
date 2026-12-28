use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const LRCLIB_GET: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH: &str = "https://lrclib.net/api/search";
const LYRICS_OVH: &str = "https://api.lyrics.ovh/v1";
const USER_AGENT: &str = "AuroraMP/1.0 (desktop; https://auroramp.vercel.app)";

fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(input.as_bytes()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsCandidate {
    pub id: String,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration: f64,
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
    pub last_timestamp: Option<f64>,
    pub duration_diff: Option<f64>,
    pub score: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BestLyrics {
    pub lyrics: String,
    pub is_synced: bool,
    pub source: String,
    pub matched_duration: Option<f64>,
    pub duration_diff: Option<f64>,
    pub candidates: Vec<LyricsCandidate>,
}

fn value_string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn last_timestamp(lrc: Option<&str>) -> Option<f64> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"\[(\d{1,2}):(\d{2})(?:[.:](\d{1,3}))?\]").expect("valid timestamp regex")
    });
    let mut max: Option<f64> = None;
    for cap in re.captures_iter(lrc?) {
        let mins: f64 = cap[1].parse().unwrap_or(0.0);
        let secs: f64 = cap[2].parse().unwrap_or(0.0);
        let frac = cap.get(3).map(|m| m.as_str()).unwrap_or("");
        let ms: f64 = if frac.is_empty() {
            0.0
        } else {
            format!("{frac:0<3}").chars().take(3).collect::<String>().parse().unwrap_or(0.0)
        };
        let total = mins * 60.0 + secs + ms / 1000.0;
        if max.map_or(true, |current| total > current) {
            max = Some(total);
        }
    }
    max
}

pub fn clean_lyrics_title(title: &str) -> String {
    static NOISE: OnceLock<Regex> = OnceLock::new();
    static TOPIC: OnceLock<Regex> = OnceLock::new();
    static SPACES: OnceLock<Regex> = OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        Regex::new(r"(?i)[\(\[](?:official\s*(?:music\s*)?video|lyrics?\s*video|audio|hd|hq)[\)\]]")
            .expect("valid lyrics noise regex")
    });
    let topic = TOPIC
        .get_or_init(|| Regex::new(r"(?i)\s*[-–]\s*topic\s*$").expect("valid lyrics topic regex"));
    let spaces = SPACES.get_or_init(|| Regex::new(r"\s+").expect("valid whitespace regex"));
    let cleaned = noise.replace_all(title, " ");
    let cleaned = topic.replace(&cleaned, "");
    spaces.replace_all(cleaned.trim(), " ").to_string()
}

pub fn clean_lyrics_artist(artist: &str) -> String {
    static TOPIC: OnceLock<Regex> = OnceLock::new();
    static VEVO: OnceLock<Regex> = OnceLock::new();
    let topic = TOPIC
        .get_or_init(|| Regex::new(r"(?i)\s*[-–]\s*topic\s*$").expect("valid artist topic regex"));
    let vevo = VEVO.get_or_init(|| Regex::new(r"(?i)vevo\s*$").expect("valid vevo regex"));
    vevo.replace(topic.replace(artist.trim(), "").trim(), "")
        .trim()
        .to_string()
}

fn clean_noise(value: &str) -> String {
    static NOISE: OnceLock<Regex> = OnceLock::new();
    static SPACES: OnceLock<Regex> = OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        Regex::new(r"(?i)[\[(]\s*(?:official\s*(?:music\s*)?(?:video|audio|visualizer|lyric\s*video)|lyrics?|hd|hq|320\s*kbps|flac|explicit|clean|remastered(?:\s*\d{4})?|audio)\s*[\])]").expect("valid noise regex")
    });
    let spaces = SPACES.get_or_init(|| Regex::new(r"\s{2,}").expect("valid spaces regex"));
    spaces.replace_all(noise.replace_all(value, "").trim(), " ").trim().to_string()
}

/// Mirrors `cleanTrackStrings` in `src/lib/lyricsClient.ts`.
pub fn clean_track_strings(
    title: &str,
    author: &str,
    album: &str,
) -> (String, String, String, String, String) {
    static EXT: OnceLock<Regex> = OnceLock::new();
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    static UNKNOWN: OnceLock<Regex> = OnceLock::new();
    let ext = EXT.get_or_init(|| Regex::new(r"(?i)\.(mp3|flac|wav|ogg|m4a|opus|aac|wma)$").unwrap());
    let number = NUMBER.get_or_init(|| Regex::new(r"^\d{1,3}\s*[-._)]\s+").unwrap());
    let unknown = UNKNOWN.get_or_init(|| Regex::new(r"(?i)^unknown(\s+artist)?$").unwrap());
    let raw_title = ext.replace(title.trim(), "").trim().to_string();
    let mut raw_title = number.replace(&raw_title, "").trim().to_string();
    let mut raw_artist = author.trim().to_string();
    if (raw_artist.is_empty() || unknown.is_match(&raw_artist)) && raw_title.contains(" - ") {
        if let Some((artist, rest)) = raw_title.split_once(" - ") {
            if !artist.trim().is_empty() {
                raw_artist = artist.trim().to_string();
                raw_title = rest.trim().to_string();
            }
        }
    }
    let title_clean = clean_noise(&raw_title);
    let artist_clean = if unknown.is_match(&raw_artist) { String::new() } else { clean_noise(&raw_artist) };
    (
        if title_clean.is_empty() { raw_title.clone() } else { title_clean },
        artist_clean,
        album.trim().to_string(),
        raw_title,
        raw_artist,
    )
}

fn tokenize(value: &str) -> HashSet<String> {
    value
        .to_lowercase()
        .chars()
        .map(|ch| if ch.is_alphanumeric() { ch } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .filter(|token| token.chars().count() >= 2)
        .map(str::to_string)
        .collect()
}

fn text_similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let set_a = tokenize(a);
    let set_b = tokenize(b);
    if set_a.is_empty() || set_b.is_empty() {
        return 0.0;
    }
    let overlap = set_a.intersection(&set_b).count() as f64;
    (2.0 * overlap) / (set_a.len() + set_b.len()) as f64
}

fn score_candidate(
    raw: &Value,
    query_title: &str,
    query_artist: &str,
    target_duration: f64,
) -> Option<LyricsCandidate> {
    let synced = value_string(raw, "syncedLyrics");
    let plain = value_string(raw, "plainLyrics");
    if synced.is_none() && plain.is_none() {
        return None;
    }
    let track_name = value_string(raw, "trackName")
        .or_else(|| value_string(raw, "name"))
        .unwrap_or_default();
    let artist_name = value_string(raw, "artistName").unwrap_or_default();
    let album_name = value_string(raw, "albumName");
    let cand_duration = raw
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(0.0);
    let last_ts = last_timestamp(synced.as_deref());

    let mut score = if synced.is_some() { 1000.0 } else { 220.0 };
    let mut duration_diff: Option<f64> = None;
    if target_duration > 0.0 && cand_duration > 0.0 {
        let diff = (cand_duration - target_duration).abs();
        duration_diff = Some(diff);
        if diff <= 1.0 {
            score += 650.0;
        } else if diff <= 2.5 {
            score += 560.0 - diff * 25.0;
        } else if diff <= 6.0 {
            score += 450.0 - diff * 22.0;
        } else if diff <= 15.0 {
            score += 300.0 - diff * 12.0;
        } else if diff <= 35.0 {
            score += 120.0 - diff * 4.0;
        } else {
            score -= diff * 3.5;
        }
    } else if target_duration > 0.0 {
        if let Some(last) = last_ts {
            let end_gap = target_duration - last;
            duration_diff = Some(end_gap.abs());
            if (-1.5..=25.0).contains(&end_gap) {
                score += 320.0 - (end_gap - 4.0).abs() * 8.0;
            } else if end_gap < -2.0 {
                score -= 220.0;
            }
        }
    }
    if target_duration > 0.0 {
        if let Some(last) = last_ts {
            if last > target_duration + 3.5 {
                score -= (last - target_duration) * 18.0;
            }
        }
    }
    let title_sim = text_similarity(query_title, &track_name);
    let artist_sim = if query_artist.is_empty() {
        0.5
    } else {
        text_similarity(query_artist, &artist_name)
    };
    score += title_sim * 260.0 + artist_sim * 180.0;
    if title_sim < 0.15 && artist_sim < 0.15 {
        score -= 400.0;
    }

    let id = match raw.get("id") {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(text)) => text.clone(),
        _ => format!("hash-{}", sha256_hex(&format!("{artist_name}|{track_name}"))),
    };
    Some(LyricsCandidate {
        id: format!("lrclib-{id}"),
        track_name,
        artist_name,
        album_name,
        duration: cand_duration,
        instrumental: raw.get("instrumental").and_then(Value::as_bool).unwrap_or(false),
        plain_lyrics: plain,
        synced_lyrics: synced,
        last_timestamp: last_ts,
        duration_diff,
        score,
        source: "lrclib".to_string(),
    })
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|error| error.to_string())
}

async fn fetch_json(client: &reqwest::Client, url: &str) -> Option<Value> {
    let response = client.get(url).header("Accept", "application/json").send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.json::<Value>().await.ok()
}

async fn fetch_lyrics_ovh(client: &reqwest::Client, artist: &str, title: &str) -> Option<LyricsCandidate> {
    if artist.is_empty() || title.is_empty() {
        return None;
    }
    let url = format!(
        "{LYRICS_OVH}/{}/{}",
        urlencoding::encode(artist),
        urlencoding::encode(title)
    );
    let payload = fetch_json(client, &url).await?;
    let lyrics = payload
        .get("lyrics")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())?
        .to_string();
    Some(LyricsCandidate {
        id: "-1".to_string(),
        track_name: title.to_string(),
        artist_name: artist.to_string(),
        album_name: None,
        duration: 0.0,
        instrumental: false,
        plain_lyrics: Some(lyrics),
        synced_lyrics: None,
        last_timestamp: None,
        duration_diff: None,
        score: 100.0,
        source: "lyrics.ovh".to_string(),
    })
}

/// Full v1.6.0 ranking/fetch flow from `src/lib/lyricsClient.ts`.
pub async fn fetch_best_lyrics(
    raw_title: &str,
    raw_author: &str,
    raw_album: &str,
    target_duration: f64,
) -> Result<Option<BestLyrics>, String> {
    let (title, artist, album, raw_title, raw_artist) =
        clean_track_strings(raw_title, raw_author, raw_album);
    if title.is_empty() {
        return Ok(None);
    }
    let client = client()?;
    let mut urls: Vec<String> = Vec::new();
    let dur_bucket = if target_duration > 0.0 {
        target_duration.round() as i64
    } else {
        0
    };
    let q = |params: &[(&str, String)]| -> String {
        params
            .iter()
            .map(|(key, value)| format!("{}={}", key, urlencoding::encode(value)))
            .collect::<Vec<_>>()
            .join("&")
    };
    if !artist.is_empty() {
        let mut params = vec![("track_name", title.clone()), ("artist_name", artist.clone())];
        if !album.is_empty() {
            params.push(("album_name", album.clone()));
        }
        urls.push(format!("{LRCLIB_SEARCH}?{}", q(&params)));
        if !album.is_empty() {
            let params = vec![("track_name", title.clone()), ("artist_name", artist.clone())];
            urls.push(format!("{LRCLIB_SEARCH}?{}", q(&params)));
        }
        let mut get_params = vec![("track_name", title.clone()), ("artist_name", artist.clone())];
        if dur_bucket > 0 {
            get_params.push(("duration", dur_bucket.to_string()));
        }
        urls.push(format!("{LRCLIB_GET}?{}", q(&get_params)));
    }
    let combined = if artist.is_empty() {
        title.clone()
    } else {
        format!("{artist} {title}")
    };
    urls.push(format!("{LRCLIB_SEARCH}?{}", q(&[("q", combined)])));
    if !raw_title.is_empty() && raw_title.to_lowercase() != title.to_lowercase() {
        let raw_q = if raw_artist.is_empty() {
            raw_title.clone()
        } else {
            format!("{raw_artist} {raw_title}")
        };
        urls.push(format!("{LRCLIB_SEARCH}?{}", q(&[("q", raw_q)])));
    }

    let mut responses = Vec::new();
    for url in urls {
        if let Some(value) = fetch_json(&client, &url).await {
            responses.push(value);
        }
    }
    let mut by_id: HashMap<String, LyricsCandidate> = HashMap::new();
    for response in responses {
        let list: Vec<&Value> = match &response {
            Value::Array(items) => items.iter().collect(),
            _ => vec![&response],
        };
        for item in list {
            if let Some(scored) = score_candidate(item, &title, &artist, target_duration) {
                let replace = by_id
                    .get(&scored.id)
                    .map_or(true, |existing| scored.score > existing.score);
                if replace {
                    by_id.insert(scored.id.clone(), scored);
                }
            }
        }
    }
    let mut candidates: Vec<LyricsCandidate> = by_id.into_values().collect();
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    candidates.truncate(8);

    if let Some(best) = candidates.first() {
        if let Some(lyrics) = best.synced_lyrics.clone().or_else(|| best.plain_lyrics.clone()) {
            if !lyrics.is_empty() {
                return Ok(Some(BestLyrics {
                    lyrics,
                    is_synced: best.synced_lyrics.is_some(),
                    source: "lrclib".to_string(),
                    matched_duration: if best.duration > 0.0 {
                        Some(best.duration)
                    } else {
                        best.last_timestamp
                    },
                    duration_diff: best.duration_diff,
                    candidates,
                }));
            }
        }
    }

    if let Some(fallback) = fetch_lyrics_ovh(&client, if artist.is_empty() { &raw_artist } else { &artist }, &title).await {
        let lyrics = fallback.plain_lyrics.clone().unwrap_or_default();
        return Ok(Some(BestLyrics {
            lyrics,
            is_synced: false,
            source: "lyrics.ovh".to_string(),
            matched_duration: None,
            duration_diff: None,
            candidates: vec![fallback],
        }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::{clean_lyrics_artist, clean_lyrics_title, clean_track_strings, last_timestamp};

    #[test]
    fn strips_upload_noise_from_titles() {
        assert_eq!(clean_lyrics_title("Song Name (Official Music Video)"), "Song Name");
        assert_eq!(clean_lyrics_title("Song Name [Lyric Video]"), "Song Name");
        assert_eq!(clean_lyrics_title("Song Name - Topic"), "Song Name");
    }

    #[test]
    fn strips_vevo_and_topic_from_artists() {
        assert_eq!(clean_lyrics_artist("ArtistVEVO"), "Artist");
        assert_eq!(clean_lyrics_artist("Artist - Topic"), "Artist");
    }

    #[test]
    fn cleans_track_strings_and_timestamps() {
        let (title, artist, _, _, _) = clean_track_strings("01 - Song (Official Video).mp3", "", "Album");
        assert_eq!(title, "Song");
        assert_eq!(artist, "");
        assert!((last_timestamp(Some("[00:65.50]\n[02:03.25]")).unwrap() - 123.25).abs() < 0.001);
    }
}
