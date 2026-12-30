use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::theme::{APP_VERSION, PREVIOUS_APP_VERSION};

pub const GITHUB_REPO: &str = "m1nem/aurora-desktop";
pub const GITHUB_URL: &str = "https://github.com/m1nem/aurora-desktop";
pub const RELEASES_URL: &str = "https://github.com/m1nem/aurora-desktop/releases";

const SUCCESS_TTL_MS: i64 = 24 * 60 * 60 * 1000;
const FAILURE_TTL_MS: i64 = 5 * 60 * 1000;
const MAX_BULLETS: usize = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogResult {
    pub ok: bool,
    pub bullets: Vec<String>,
    pub source: Option<String>,
    pub from_tag: Option<String>,
    pub to_tag: String,
    pub range_label: String,
    pub url: String,
    pub compare_url: String,
    pub failure: Option<String>,
    pub fetched_at: i64,
}


pub fn builtin_release_notes(version: &str) -> Option<Vec<String>> {
    match normalize_version(version).as_str() {
        "1.8.0" => Some(vec![
            "Added the native pure-Rust Android app with Liquid Glass and Audio Terminal interfaces, plus release workflow builds for arm64-v8a and armeabi-v7a.".to_string(),
            "Added PIN-free LAN PC Remote on Android with OS hostname auto-discovery, saved reconnect, streaming uploads, hardware volume routing, and fullscreen controls.".to_string(),
            "Added a persistent album cover cache on desktop and Android with a Storage toggle, automatic backfill, Clear stats, and PC artwork caching.".to_string(),
            "Added Android system font fallback for CJK, Cyrillic, and other Unicode lyrics and library text.".to_string(),
            "Fixed playlist-scoped playback and repeat modes, added RemotePc playlist payload matching, and cleared stale local highlights when connecting to a PC.".to_string(),
            "Fixed idempotent desktop custom/native title-bar switching and Fedora/Bazzite RPM SONAME dependency generation.".to_string(),
            "Restructured Marketplace: bundled plugins and Discord Rich Presence moved out of Settings, yt-dlp Install dependencies moved into Marketplace → Plugins → yt-dlp, and Android now has a full Marketplace.".to_string(),
            "Added the shared plugins/ manifest registry and community review workflow so approved plugins appear on desktop and Android after a rebuild.".to_string(),
            "Fixed desktop Settings scroll jumps on button clicks, added swipe-down dismiss for Now Playing and PC Remote, and polished overlay, accordion, cover, and panel animations.".to_string(),
        ]),
        "1.7.0" => Some(vec![
        "Rebuilt AuroraMP as a single native pure-Rust iced/wgpu desktop app; removed the Tauri/React/Vite stack.".to_string(),
        "Glass and Audio Terminal modes now share one native renderer with crisp opaque Glass Effects OFF mode and rich frosted ON mode.".to_string(),
        "Performance and log-spam overhaul: throttled/deduplicated MPRIS updates, lazy audio device initialization, cached SVG handles, and quiet dependency logging.".to_string(),
        "Removed all account, login, 2FA, email, and keyring code; local SQLite libraries remain compatible without migration prompts.".to_string(),
        "Added right-click track context menus with Like/Unlike and automatic Liked playlist management, Play Next, Add to Queue, Add to Playlist, and Track Details.".to_string(),
        "Added Up Next queue drawer with reorder/remove/clear, Sleep Timer (15/30/45/60 min or end of track), and keyboard shortcuts overlay (? or Ctrl+/).".to_string(),
        "Added drag-and-drop audio import, library sorting and Liked filter, mouse-wheel seek/volume, and focused-window keyboard shortcuts.".to_string(),
        "Completed Exportify CSV remote YouTube Music matching and yt-dlp download queue with variant protection and live progress.".to_string(),
        "Fixed restored-track Play startup, silky continuous gradient lyric sweep with pure-Rust romanization, and Linux desktop integration.".to_string(),
        ]),
        _ => None,
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn normalize_version(value: &str) -> String {
    value.trim().trim_start_matches(['v', 'V']).to_string()
}

pub fn compare_versions(a: &str, b: &str) -> i32 {
    let left_owned = normalize_version(a);
    let right_owned = normalize_version(b);
    let left: Vec<&str> = left_owned.split(['.', '-']).collect();
    let right: Vec<&str> = right_owned.split(['.', '-']).collect();
    let length = left.len().max(right.len());
    for i in 0..length {
        let l = left.get(i).copied().unwrap_or("0");
        let r = right.get(i).copied().unwrap_or("0");
        match (l.parse::<i64>(), r.parse::<i64>()) {
            (Ok(ln), Ok(rn)) if ln != rn => return if ln < rn { -1 } else { 1 },
            (Ok(_), Ok(_)) => continue,
            _ if l != r => return if l < r { -1 } else { 1 },
            _ => continue,
        }
    }
    0
}

fn clean_line(line: &str) -> String {
    let no_tags = regex::Regex::new(r"<[^>]*>").unwrap().replace_all(line, "");
    let no_images = regex::Regex::new(r"!\[[^\]]*\]\([^)]*\)")
        .unwrap()
        .replace_all(&no_tags, "");
    let links = regex::Regex::new(r"\[([^\]]+)\]\([^)]*\)")
        .unwrap()
        .replace_all(&no_images, "$1");
    let no_md = regex::Regex::new(r"[*_`~]").unwrap().replace_all(&links, "");
    no_md.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_noise_commit(message: &str) -> bool {
    let first = message.lines().next().unwrap_or("").trim().to_lowercase();
    if first.is_empty() {
        return true;
    }
    first.starts_with("merge ")
        || first == "changed the project versions"
        || first.starts_with("release: auroramp")
        || first.starts_with("bump version")
        || first.starts_with("bumped version")
}

fn unique_bullets(items: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for raw in items {
        let text = clean_line(&raw);
        if text.is_empty() {
            continue;
        }
        if seen.insert(text.to_lowercase()) {
            out.push(text);
            if out.len() >= MAX_BULLETS {
                break;
            }
        }
    }
    out
}

fn parse_compare_payload(payload: &Value) -> Vec<String> {
    let mut messages = Vec::new();
    if let Some(commits) = payload.get("commits").and_then(Value::as_array) {
        for entry in commits {
            let message = entry
                .get("commit")
                .and_then(|c| c.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if message.is_empty() || is_noise_commit(message) {
                continue;
            }
            messages.push(message.lines().next().unwrap_or("").to_string());
        }
    }
    unique_bullets(messages)
}

fn parse_release_body(body: &str) -> Vec<String> {
    let mut bullets = Vec::new();
    let mut plain = Vec::new();
    let mut in_code = false;
    for raw_line in body.replace("\r\n", "\n").split('\n') {
        let line = raw_line.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || line.is_empty() || (line.starts_with("<!--") && line.ends_with("-->")) {
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let lower = clean_line(line).to_lowercase();
        if lower.starts_with("full changelog")
            || lower.starts_with("contributors")
            || lower.starts_with("new contributors")
        {
            continue;
        }
        let bullet = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("+ "))
            .or_else(|| {
                let trimmed = line.trim_start_matches(|c: char| c.is_ascii_digit());
                trimmed
                    .strip_prefix(".) ")
                    .or_else(|| trimmed.strip_prefix(") "))
            });
        if let Some(text) = bullet {
            let cleaned = clean_line(text);
            if !cleaned.is_empty() {
                bullets.push(cleaned);
            }
            continue;
        }
        if !line.starts_with('>') && !line.starts_with("![") && !line.starts_with("[![") {
            let text = clean_line(line);
            if text.chars().count() > 2 {
                plain.push(text);
            }
        }
    }
    unique_bullets(if bullets.is_empty() { plain } else { bullets })
}

fn release_tag_candidates(version: &str) -> Vec<String> {
    let normalized = normalize_version(version);
    vec![format!("v{normalized}"), normalized]
}

async fn fetch_json(client: &reqwest::Client, url: &str) -> (u16, Option<Value>) {
    match client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "AuroraMP-native")
        .timeout(Duration::from_secs(9))
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status().as_u16();
            if !response.status().is_success() {
                return (status, None);
            }
            (status, response.json::<Value>().await.ok())
        }
        Err(_) => (0, None),
    }
}

async fn fetch_release_notes(client: &reqwest::Client, version: &str) -> Option<(Vec<String>, String)> {
    for tag in release_tag_candidates(version) {
        let url = format!(
            "https://api.github.com/repos/{GITHUB_REPO}/releases/tags/{}",
            urlencoding::encode(&tag)
        );
        let (status, data) = fetch_json(client, &url).await;
        if status == 404 {
            continue;
        }
        if status != 200 {
            return None;
        }
        let data = data?;
        let body = data.get("body").and_then(Value::as_str).unwrap_or("");
        let bullets = parse_release_body(body);
        if bullets.is_empty() {
            return None;
        }
        let url = data
            .get("html_url")
            .and_then(Value::as_str)
            .filter(|u| u.starts_with("https://"))
            .map(str::to_string)
            .unwrap_or_else(|| format!("{RELEASES_URL}/tag/{tag}"));
        return Some((bullets, url));
    }
    None
}

async fn fetch_compare(
    client: &reqwest::Client,
    from: &str,
    to: &str,
) -> Result<(Vec<String>, String, String, String, String), (u16, String)> {
    let mut last_status = 0u16;
    let mut last_url = format!(
        "{GITHUB_URL}/compare/{}...{}",
        urlencoding::encode(&format!("v{}", normalize_version(from))),
        urlencoding::encode(&format!("v{}", normalize_version(to)))
    );
    for from_tag in release_tag_candidates(from) {
        for to_tag in release_tag_candidates(to) {
            let compare_url = format!(
                "{GITHUB_URL}/compare/{}...{}",
                urlencoding::encode(&from_tag),
                urlencoding::encode(&to_tag)
            );
            let url = format!(
                "https://api.github.com/repos/{GITHUB_REPO}/compare/{}...{}",
                urlencoding::encode(&from_tag),
                urlencoding::encode(&to_tag)
            );
            let (status, data) = fetch_json(client, &url).await;
            if status == 200 {
                if let Some(data) = data {
                    let bullets = parse_compare_payload(&data);
                    let html_url = data
                        .get("html_url")
                        .and_then(Value::as_str)
                        .filter(|u| u.starts_with("https://"))
                        .map(str::to_string)
                        .unwrap_or(compare_url.clone());
                    return Ok((bullets, from_tag, to_tag, html_url, compare_url));
                }
            }
            last_status = status;
            last_url = compare_url;
            if status != 404 {
                return Err((status, last_url));
            }
        }
    }
    Err((last_status, last_url))
}

fn failure_result(
    to_tag: String,
    from_tag: Option<String>,
    compare_url: String,
    failure: &str,
    range_label: String,
) -> ChangelogResult {
    ChangelogResult {
        ok: false,
        bullets: Vec::new(),
        source: None,
        from_tag,
        to_tag,
        range_label,
        url: compare_url.clone(),
        compare_url,
        failure: Some(failure.to_string()),
        fetched_at: now_ms(),
    }
}

async fn fetch_latest(client: &reqwest::Client, to_version: &str) -> Option<ChangelogResult> {
    if let Some((bullets, url)) = fetch_release_notes(client, to_version).await {
        return Some(ChangelogResult {
            ok: true,
            bullets,
            source: Some("release".to_string()),
            from_tag: None,
            to_tag: format!("v{}", normalize_version(to_version)),
            range_label: "Latest release notes".to_string(),
            url: url.clone(),
            compare_url: url,
            failure: None,
            fetched_at: now_ms(),
        });
    }
    let (status, data) = fetch_json(
        client,
        &format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest"),
    )
    .await;
    if status == 200 {
        if let Some(data) = data {
            let body = data.get("body").and_then(Value::as_str).unwrap_or("");
            let bullets = parse_release_body(body);
            if !bullets.is_empty() {
                let tag = data
                    .get("tag_name")
                    .and_then(Value::as_str)
                    .unwrap_or(&format!("v{}", normalize_version(to_version)))
                    .to_string();
                let url = data
                    .get("html_url")
                    .and_then(Value::as_str)
                    .filter(|u| u.starts_with("https://"))
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{RELEASES_URL}/tag/{tag}"));
                return Some(ChangelogResult {
                    ok: true,
                    bullets,
                    source: Some("release".to_string()),
                    from_tag: None,
                    to_tag: tag,
                    range_label: "Latest release notes".to_string(),
                    url: url.clone(),
                    compare_url: url,
                    failure: None,
                    fetched_at: now_ms(),
                });
            }
        }
    }
    let (status, data) = fetch_json(
        client,
        &format!("https://api.github.com/repos/{GITHUB_REPO}/tags?per_page=5"),
    )
    .await;
    if status == 200 {
        if let Some(data) = data {
            let names: Vec<String> = data
                .as_array()
                .map(|list| {
                    list.iter()
                        .filter_map(|entry| entry.get("name").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            if names.len() >= 2 {
                let from = normalize_version(&names[1]);
                let to = normalize_version(&names[0]);
                if let Ok((bullets, from_tag, to_tag, url, compare_url)) =
                    fetch_compare(client, &from, &to).await
                {
                    if !bullets.is_empty() {
                        return Some(ChangelogResult {
                            ok: true,
                            bullets,
                            source: Some("tags".to_string()),
                            from_tag: Some(from_tag.clone()),
                            to_tag: to_tag.clone(),
                            range_label: format!("{from_tag} → {to_tag}"),
                            url,
                            compare_url,
                            failure: None,
                            fetched_at: now_ms(),
                        });
                    }
                }
            }
        }
    }
    None
}

pub async fn fetch_changelog(
    prev_version: Option<String>,
    curr_version: &str,
    cached: Option<Value>,
) -> ChangelogResult {
    let curr = curr_version.to_string();
    let has_range = prev_version
        .as_deref()
        .map(|p| compare_versions(p, &curr) < 0)
        .unwrap_or(false);
    let key = if has_range {
        format!(
            "{}->{}",
            normalize_version(prev_version.as_deref().unwrap_or("")),
            normalize_version(&curr)
        )
    } else {
        format!("latest->{}", normalize_version(&curr))
    };

    if let Some(cache) = &cached {
        let entries = cache
            .get("entries")
            .and_then(Value::as_object)
            .or_else(|| cache.as_object());
        if let Some(entry) = entries.and_then(|map| map.get(&key)) {
            let fetched_at = entry.get("fetchedAt").and_then(Value::as_i64).unwrap_or(0);
            let result_value = entry.get("result").unwrap_or(entry);
            if let Ok(result) = serde_json::from_value::<ChangelogResult>(result_value.clone()) {
                let curr_norm = normalize_version(&curr);
                let stale_builtin = (curr_norm == "1.7.0" && (
                    !result.ok
                    || result.bullets.iter().any(|b| b.contains("data-ui-mode") || b.contains("currentColor") || b.contains("webkit") || b.contains("Tauri"))
                    || result.bullets.len() < 6
                )) || (curr_norm == "1.8.0" && (
                    !result.ok
                    || result.bullets.len() < 6
                    || !result.compare_url.contains("v1.7.0...v1.8.0")
                ));
                let ttl = if result.ok { SUCCESS_TTL_MS } else { FAILURE_TTL_MS };
                if !stale_builtin && now_ms() - fetched_at < ttl {
                    return result;
                }
            }
        }
    }

    if let Some(notes) = builtin_release_notes(&curr) {
        let curr_norm = normalize_version(&curr);
        let to = format!("v{curr_norm}");
        let from_version = prev_version
            .as_deref()
            .filter(|p| compare_versions(p, &curr) < 0)
            .map(str::to_string)
            .or_else(|| {
                if compare_versions(PREVIOUS_APP_VERSION, &curr) < 0 {
                    Some(PREVIOUS_APP_VERSION.to_string())
                } else {
                    None
                }
            });
        let from = from_version.map(|p| format!("v{}", normalize_version(&p)));
        let range_label = from.as_ref().map(|f| format!("{f} → {to}")).unwrap_or_else(|| "Latest release notes".to_string());
        let compare_url = from.as_ref().map(|f| format!("{GITHUB_URL}/compare/{f}...{to}")).unwrap_or_else(|| format!("{RELEASES_URL}/tag/{to}"));
        return ChangelogResult {
            ok: true,
            bullets: notes,
            source: Some("builtin".to_string()),
            from_tag: from,
            to_tag: to.clone(),
            range_label,
            url: compare_url.clone(),
            compare_url,
            failure: None,
            fetched_at: now_ms(),
        };
    }

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(client) => client,
        Err(_) => {
            return failure_result(
                format!("v{}", normalize_version(&curr)),
                prev_version.map(|p| format!("v{}", normalize_version(&p))),
                RELEASES_URL.to_string(),
                "offline",
                "Latest release notes".to_string(),
            );
        }
    };

    if has_range {
        let from = normalize_version(prev_version.as_deref().unwrap_or(""));
        let to = normalize_version(&curr);
        let fallback_compare = format!(
            "{GITHUB_URL}/compare/{}...{}",
            urlencoding::encode(&format!("v{from}")),
            urlencoding::encode(&format!("v{to}"))
        );
        if let Some((bullets, url)) = fetch_release_notes(&client, &curr).await {
            return ChangelogResult {
                ok: true,
                bullets,
                source: Some("release".to_string()),
                from_tag: Some(format!("v{from}")),
                to_tag: format!("v{to}"),
                range_label: format!("v{from} → v{to}"),
                url,
                compare_url: fallback_compare,
                failure: None,
                fetched_at: now_ms(),
            };
        }
        match fetch_compare(&client, &from, &to).await {
            Ok((bullets, from_tag, to_tag, url, compare_url)) => {
                if !bullets.is_empty() {
                    ChangelogResult {
                        ok: true,
                        bullets,
                        source: Some("compare".to_string()),
                        from_tag: Some(from_tag.clone()),
                        to_tag: to_tag.clone(),
                        range_label: format!("{from_tag} → {to_tag}"),
                        url,
                        compare_url,
                        failure: None,
                        fetched_at: now_ms(),
                    }
                } else {
                    failure_result(
                        format!("v{to}"),
                        Some(format!("v{from}")),
                        compare_url,
                        "unavailable",
                        format!("v{from} → v{to}"),
                    )
                }
            }
            Err((status, compare_url)) => {
                let failure = if status == 404 {
                    "unpublished"
                } else if status == 0 || status == 408 {
                    "offline"
                } else {
                    "unavailable"
                };
                failure_result(
                    format!("v{to}"),
                    Some(format!("v{from}")),
                    compare_url,
                    failure,
                    format!("v{from} → v{to}"),
                )
            }
        }
    } else {
        if let Some(result) = fetch_latest(&client, &curr).await {
            return result;
        }
        let (status, _) = fetch_json(&client, &format!("https://api.github.com/repos/{GITHUB_REPO}")).await;
        let failure = if status == 0 || status == 408 {
            "offline"
        } else {
            "unavailable"
        };
        failure_result(
            format!("v{}", normalize_version(&curr)),
            None,
            format!("{RELEASES_URL}/tag/v{}", normalize_version(&curr)),
            failure,
            "Latest release notes".to_string(),
        )
    }
}

pub fn cache_key(prev: Option<&str>, curr: &str) -> String {
    if let Some(prev) = prev {
        if compare_versions(prev, curr) < 0 {
            return format!(
                "{}->{}",
                normalize_version(prev),
                normalize_version(curr)
            );
        }
    }
    format!("latest->{}", normalize_version(curr))
}

#[allow(dead_code)]
pub fn default_previous_version() -> &'static str {
    PREVIOUS_APP_VERSION
}

#[allow(dead_code)]
pub fn current_version() -> &'static str {
    APP_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_like_v160() {
        assert_eq!(compare_versions("1.5.0", "1.6.0"), -1);
        assert_eq!(compare_versions("v1.6.0", "1.6.0"), 0);
        assert_eq!(compare_versions("1.7.0", "1.6.0"), 1);
    }

    #[test]
    fn provides_180_release_notes_and_previous_version() {
        let notes = builtin_release_notes("1.8.0").expect("1.8.0 builtin notes");
        assert!(notes.len() >= 6);
        assert!(notes.iter().any(|line| line.contains("Marketplace")));
        assert!(notes.iter().any(|line| line.contains("arm64-v8a") && line.contains("armeabi-v7a")));
        assert_eq!(PREVIOUS_APP_VERSION, "1.7.0");
    }

    #[test]
    fn parses_compare_and_release_bullets() {
        let payload = serde_json::json!({
            "commits": [
                {"commit": {"message": "Added parity\n\ndetails"}},
                {"commit": {"message": "Merge branch main"}},
                {"commit": {"message": "Fixed layout"}}
            ]
        });
        assert_eq!(
            parse_compare_payload(&payload),
            vec!["Added parity".to_string(), "Fixed layout".to_string()]
        );
        let body = "## Changes\n- **Added** [thing](https://x)\n- Fixed bug\n";
        assert_eq!(parse_release_body(body), vec!["Added thing".to_string(), "Fixed bug".to_string()]);
    }
}
