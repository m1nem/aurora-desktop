use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;
use tokio::sync::RwLock;

use crate::backend::error::{AppError, AppResult};
use crate::backend::models::track::SearchResult;
use crate::backend::process::HideConsole;
use crate::backend::networking::youtube::{clean_artist_name, clean_track_title};
use crate::backend::storage::paths::AppPaths;

#[derive(Debug, Clone)]
pub struct YtDlpCommand {
    pub program: OsString,
    pub prefix_args: Vec<OsString>,
    pub source: String,
}

static RESOLVED: RwLock<Option<YtDlpCommand>> = RwLock::const_new(None);
const VERSION_TIMEOUT: Duration = Duration::from_secs(15);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

fn bundled_binary(paths: &AppPaths) -> PathBuf {
    #[cfg(windows)]
    {
        paths.bin_dir.join("yt-dlp.exe")
    }
    #[cfg(not(windows))]
    {
        paths.bin_dir.join("yt-dlp")
    }
}

#[allow(unused_mut)]
fn common_binary_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let local = PathBuf::from(local);
            dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
            let packages = local.join("Microsoft").join("WinGet").join("Packages");
            if let Ok(entries) = std::fs::read_dir(&packages) {
                for entry in entries.flatten() {
                    let root = entry.path();
                    for sub in ["", "bin", "ffmpeg/bin", "yt-dlp"] {
                        let candidate = if sub.is_empty() { root.clone() } else { root.join(sub) };
                        if candidate.is_dir() {
                            dirs.push(candidate);
                        }
                    }
                }
            }
        }
    }
    dirs
}

pub(crate) fn executable_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

fn candidate_files(paths: &AppPaths, base: &str) -> Vec<(PathBuf, &'static str)> {
    let mut out = Vec::new();
    let name = executable_name(base);
    let env_specific = if base == "yt-dlp" {
        ["AURORA_YTDLP_PATH", "YT_DLP_PATH"].as_slice()
    } else {
        ["AURORA_FFMPEG_PATH"].as_slice()
    };
    // 1. User-configured path.
    for variable in env_specific {
        if let Some(value) = std::env::var_os(variable) {
            if !value.is_empty() {
                let path = PathBuf::from(&value);
                let path = if path.is_dir() { path.join(&name) } else { path };
                out.push((path, "env"));
            }
        }
    }
    // 2. Aurora's managed local bin directory.
    out.push((paths.bin_dir.join(&name), "managed"));
    // 3. Common OS GUI-missing install paths.
    #[cfg(target_os = "windows")]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        let links = local.join("Microsoft").join("WinGet").join("Links").join(&name);
        if links.is_file() {
            out.push((links, "winget"));
        }
        let packages = local.join("Microsoft").join("WinGet").join("Packages");
        let mut stack = vec![(packages, 0u8)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > 4 {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push((path, depth + 1));
                } else if path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(&name))
                {
                    out.push((path, "winget"));
                }
            }
        }
    }
    for dir in common_binary_dirs() {
        let candidate = dir.join(&name);
        if candidate.is_file() {
            let source = if cfg!(target_os = "macos") { "homebrew" } else { "system" };
            out.push((candidate, source));
        }
    }
    out
}

pub(crate) fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub(crate) fn resolve_ffmpeg_path(paths: &AppPaths) -> Option<(PathBuf, &'static str)> {
    let name = executable_name("ffmpeg");
    for (candidate, source) in candidate_files(paths, "ffmpeg") {
        if candidate.is_file() {
            return Some((candidate, source));
        }
    }
    find_in_path(&name).map(|path| (path, "path"))
}

fn refresh_windows_path() {
    #[cfg(target_os = "windows")]
    {
        for (key, hive) in [
            ("HKCU\\Environment", "HKCU"),
            ("HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment", "HKLM"),
        ] {
            let _ = (key, hive);
            let output = std::process::Command::new("reg")
                .hide_console()
                .args(["query", key, "/v", "Path"])
                .output();
            if let Ok(output) = output {
                let text = String::from_utf8_lossy(&output.stdout);
                if let Some(value) = text.lines().find_map(|line| {
                    let trimmed = line.trim();
                    if !trimmed.starts_with("Path") {
                        return None;
                    }
                    let pos = trimmed.find("REG_")?;
                    let tail = &trimmed[pos..];
                    let (_, value) = tail.split_once(|ch: char| ch.is_whitespace())?;
                    let value = value.trim();
                    (!value.is_empty()).then(|| value.to_string())
                }) {
                    let current = std::env::var_os("PATH").unwrap_or_default();
                    let mut joined = value;
                    if !current.is_empty() {
                        joined.push(';');
                        joined.push_str(&current.to_string_lossy());
                    }
                    unsafe {
                        std::env::set_var("PATH", joined);
                    }
                }
            }
        }
    }
}

fn release_asset_name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else if cfg!(target_arch = "aarch64") {
        "yt-dlp_linux_aarch64"
    } else if cfg!(target_arch = "arm") {
        "yt-dlp_linux_armv7l"
    } else {
        "yt-dlp_linux"
    }
}

async fn run_collect(
    program: &OsStr,
    args: &[OsString],
    timeout: Duration,
) -> Result<(i32, String, String), String> {
    #[cfg(target_os = "android")]
    {
        let archive = program.to_string_lossy().to_string();
        let string_args: Vec<String> = args
            .iter()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        let args_json = serde_json::to_string(&string_args).map_err(|error| error.to_string())?;
        let join = tokio::task::spawn_blocking(move || {
            crate::android_bridge::py_run(&archive, &args_json)
        });
        let raw = tokio::time::timeout(timeout, join)
            .await
            .map_err(|_| format!("Timed out after {}s", timeout.as_secs()))?
            .map_err(|error| format!("Embedded Python task failed: {error}"))?
            .map_err(|error| format!("Embedded Python bridge error: {error}"))?;
        let value: serde_json::Value =
            serde_json::from_str(&raw).map_err(|error| format!("Invalid Python response: {error}"))?;
        let code = value
            .get("code")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(1) as i32;
        let stdout = value
            .get("stdout")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let stderr = value
            .get("stderr")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        return Ok((code, stdout, stderr));
    }
    #[cfg(not(target_os = "android"))]
    {
    let mut command = Command::new(program);
    command
        .hide_console()
        .args(args)
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let child = command.spawn().map_err(|error| error.to_string())?;
    let output = tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .map_err(|_| format!("Timed out after {}s", timeout.as_secs()))?
        .map_err(|error| error.to_string())?;

    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
    }
}

async fn test_command(
    program: &OsStr,
    prefix_args: &[OsString],
    source: &str,
) -> Option<YtDlpCommand> {
    let mut args = prefix_args.to_vec();
    args.push("--version".into());

    let (code, stdout, _) = run_collect(program, &args, VERSION_TIMEOUT).await.ok()?;
    if code == 0 && stdout.chars().any(|ch| ch.is_ascii_digit()) && stdout.contains('.') {
        Some(YtDlpCommand {
            program: program.to_os_string(),
            prefix_args: prefix_args.to_vec(),
            source: source.to_string(),
        })
    } else {
        None
    }
}

fn temporary_binary_path(destination: &std::path::Path) -> PathBuf {
    let stem = destination
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let extension = destination
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    destination.with_file_name(format!(
        "{stem}.download-{}{extension}",
        uuid::Uuid::new_v4()
    ))
}

pub(crate) fn is_valid_audio_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.len() > 0)
        .unwrap_or(false)
        && crate::backend::media::metadata::read_duration_seconds(path) > 0
}

fn remove_partial_audio(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

async fn download_binary(paths: &AppPaths, update_existing: bool) -> AppResult<YtDlpCommand> {
    let destination = bundled_binary(paths);
    if !update_existing && destination.exists() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o755));
        }
        if let Some(command) = test_command(destination.as_os_str(), &[], "bundled").await {
            return Ok(command);
        }
        std::fs::remove_file(&destination)?;
    }

    let asset = release_asset_name();
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}");
    log::info!("Downloading official yt-dlp release asset {asset}");

    let response = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent("AuroraMP/1.0")
        .build()
        .map_err(|error| AppError::internal(error.to_string()))?
        .get(url)
        .send()
        .await
        .map_err(|error| AppError::unavailable(format!("Could not download yt-dlp: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::unavailable(format!("yt-dlp download failed: {error}")))?;
    let bytes = response.bytes().await.map_err(|error| {
        AppError::unavailable(format!("Could not read yt-dlp download: {error}"))
    })?;
    if bytes.len() < 100_000 {
        return Err(AppError::internal(
            "The downloaded yt-dlp binary was unexpectedly small.",
        ));
    }

    std::fs::create_dir_all(&paths.bin_dir)?;
    let tmp = temporary_binary_path(&destination);
    std::fs::write(&tmp, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }

    if test_command(tmp.as_os_str(), &[], "downloaded")
        .await
        .is_none()
    {
        let _ = std::fs::remove_file(&tmp);
        return Err(AppError::internal(
            "The downloaded yt-dlp binary could not be executed or returned an invalid version.",
        ));
    }

    #[cfg(windows)]
    if destination.exists() {
        let backup = temporary_binary_path(&destination);
        std::fs::rename(&destination, &backup)?;
        if let Err(error) = std::fs::rename(&tmp, &destination) {
            let _ = std::fs::rename(&backup, &destination);
            let _ = std::fs::remove_file(&tmp);
            return Err(AppError::internal(format!(
                "Could not replace the existing yt-dlp binary: {error}"
            )));
        }
        let _ = std::fs::remove_file(backup);
    } else {
        std::fs::rename(&tmp, &destination)?;
    }

    #[cfg(not(windows))]
    std::fs::rename(&tmp, &destination)?;

    let command = test_command(destination.as_os_str(), &[], "bundled")
        .await
        .ok_or_else(|| {
            AppError::internal("The installed yt-dlp binary failed its version check.")
        })?;
    log::info!("installed bundled yt-dlp at {}", destination.display());
    Ok(command)
}

async fn resolve_inner(paths: &AppPaths) -> Result<YtDlpCommand, AppError> {
    #[cfg(target_os = "android")]
    {
        if let Some(archive) = crate::backend::android_deps::installed_archive(paths) {
            let program = archive.into_os_string();
            if test_command(&program, &[], "embedded-python").await.is_some() {
                return Ok(YtDlpCommand {
                    program,
                    prefix_args: Vec::new(),
                    source: "embedded-python".to_string(),
                });
            }
        }
        return Err(AppError::unavailable(
            "yt-dlp is not installed. Open Marketplace → Plugins → yt-dlp → Install dependencies to download the official pure-Python release.",
        ));
    }
    #[cfg(not(target_os = "android"))]
    {
    refresh_windows_path();

    // 1. User-configured env path, 2. managed local bin, 3. common OS GUI paths.
    for (candidate, source) in candidate_files(paths, "yt-dlp") {
        if !candidate.exists() {
            continue;
        }
        if let Some(command) = test_command(candidate.as_os_str(), &[], source).await {
            return Ok(command);
        }
        if source == "env" {
            log::warn!(
                "Configured yt-dlp path is not a working binary: {}",
                candidate.display()
            );
        }
    }

    // 4. System PATH.
    if let Some(path) = find_in_path(&executable_name("yt-dlp")) {
        if let Some(command) = test_command(path.as_os_str(), &[], "path").await {
            return Ok(command);
        }
    }
    if let Some(command) = test_command(OsStr::new("yt-dlp"), &[], "path").await {
        return Ok(command);
    }

    for python in ["python3", "python"] {
        let prefix = vec!["-m".into(), "yt_dlp".into()];
        if let Some(command) = test_command(OsStr::new(python), &prefix, "python-module").await {
            return Ok(command);
        }
    }

    Err(AppError::unavailable(
        "yt-dlp was not found on this system. Use Install Dependencies in the YouTube Downloader plugin, set AURORA_YTDLP_PATH, or install it with your package manager.",
    ))
    }
}

pub async fn resolve_ytdlp(paths: &AppPaths) -> AppResult<YtDlpCommand> {
    let mut resolved = RESOLVED.write().await;
    if resolved.is_none() {
        *resolved = Some(resolve_inner(paths).await?);
    }
    resolved
        .clone()
        .ok_or_else(|| AppError::internal("yt-dlp resolution returned no executable."))
}

pub async fn run_ytdlp(
    paths: &AppPaths,
    args: &[OsString],
    timeout: Duration,
) -> AppResult<String> {
    let command = resolve_ytdlp(paths).await?;
    let mut all_args = command.prefix_args.clone();
    all_args.extend_from_slice(args);

    let (code, stdout, stderr) = run_collect(command.program.as_os_str(), &all_args, timeout)
        .await
        .map_err(AppError::internal)?;

    if code == 0 {
        return Ok(stdout);
    }

    let tail: String = {
        let combined = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        let chars: Vec<char> = combined.trim().chars().collect();
        chars[chars.len().saturating_sub(1200)..].iter().collect()
    };
    Err(AppError::internal(format!(
        "yt-dlp exited with code {code}: {tail}"
    )))
}

#[cfg(target_os = "android")]
fn android_audio_extensions() -> [&'static str; 5] {
    ["m4a", "mp3", "webm", "ogg", "opus"]
}

/// Returns an existing, valid cached download for a video id.
pub fn cached_audio(paths: &AppPaths, video_id: &str) -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        for ext in android_audio_extensions() {
            let candidate = paths.downloads_dir.join(format!("{video_id}.{ext}"));
            if is_valid_audio_file(&candidate) {
                return Some(candidate);
            }
        }
        None
    }
    #[cfg(not(target_os = "android"))]
    {
        let candidate = paths.downloads_dir.join(format!("{video_id}.mp3"));
        is_valid_audio_file(&candidate).then_some(candidate)
    }
}

/// Downloads a YouTube video's audio into the app media root as MP3.
/// Returns an existing file unchanged (the download cache).
#[cfg(not(target_os = "android"))]
pub async fn download_audio(paths: &AppPaths, video_id: &str) -> AppResult<PathBuf> {
    if video_id.len() > 32
        || video_id.is_empty()
        || !video_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(AppError::bad_request("Invalid id"));
    }

    std::fs::create_dir_all(&paths.downloads_dir)?;
    let absolute = paths.downloads_dir.join(format!("{video_id}.mp3"));
    if is_valid_audio_file(&absolute) {
        return Ok(absolute);
    }
    if absolute.exists() {
        std::fs::remove_file(&absolute)?;
    }

    let template = paths.downloads_dir.join(format!("{video_id}.%(ext)s"));
    let mut args: Vec<OsString> = [
        "--extract-audio",
        "--audio-format",
        "mp3",
        "--audio-quality",
        "0",
        "--format",
        "bestaudio/best",
        "--no-playlist",
        "--no-warnings",
        "--no-part",
        "--no-mtime",
        "--restrict-filenames",
        "--retries",
        "3",
        "--fragment-retries",
        "3",
        "--concurrent-fragments",
        "4",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.extend(ffmpeg_args(paths));
    args.extend(cookie_args());
    args.push("-o".into());
    args.push(template.into_os_string());
    args.push(format!("https://www.youtube.com/watch?v={video_id}").into());

    if let Err(error) = run_ytdlp(paths, &args, Duration::from_secs(300)).await {
        if let Err(cleanup_error) = remove_partial_audio(&absolute) {
            return Err(AppError::internal(format!(
                "{}; incomplete output could not be removed: {cleanup_error}",
                error.message
            )));
        }
        return Err(error);
    }

    if !is_valid_audio_file(&absolute) {
        let cleanup_error = remove_partial_audio(&absolute).err();
        return Err(AppError::internal(
            cleanup_error.map_or_else(
                || "yt-dlp finished but did not produce a valid MP3. Make sure ffmpeg is installed (or set AURORA_FFMPEG_PATH).".to_string(),
                |error| format!("yt-dlp did not produce a valid MP3, and incomplete output cleanup failed: {error}"),
            ),
        ));
    }
    Ok(absolute)
}

/// Android downloads native-playable audio directly via yt-dlp (no ffmpeg
/// postprocessor, no `execve` of writable storage). Preference is M4A/AAC
/// because `symphonia`/`rodio` decode it natively.
#[cfg(target_os = "android")]
pub async fn download_audio(paths: &AppPaths, video_id: &str) -> AppResult<PathBuf> {
    if video_id.len() > 32
        || video_id.is_empty()
        || !video_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(AppError::bad_request("Invalid id"));
    }
    std::fs::create_dir_all(&paths.downloads_dir)?;
    if let Some(existing) = cached_audio(paths, video_id) {
        return Ok(existing);
    }
    for ext in android_audio_extensions() {
        let stale = paths.downloads_dir.join(format!("{video_id}.{ext}"));
        if stale.exists() {
            let _ = std::fs::remove_file(stale);
        }
    }

    let template = paths.downloads_dir.join(format!("{video_id}.%(ext)s"));
    let mut args: Vec<OsString> = [
        "--format",
        "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio",
        "--no-playlist",
        "--no-warnings",
        "--no-part",
        "--no-mtime",
        "--restrict-filenames",
        "--retries",
        "3",
        "--fragment-retries",
        "3",
        "--concurrent-fragments",
        "4",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.extend(cookie_args());
    args.push("-o".into());
    args.push(template.into_os_string());
    args.push(format!("https://www.youtube.com/watch?v={video_id}").into());

    if let Err(error) = run_ytdlp(paths, &args, Duration::from_secs(300)).await {
        for ext in android_audio_extensions() {
            let _ = std::fs::remove_file(paths.downloads_dir.join(format!("{video_id}.{ext}")));
        }
        return Err(error);
    }

    if let Some(downloaded) = cached_audio(paths, video_id) {
        Ok(downloaded)
    } else {
        for ext in android_audio_extensions() {
            let _ = std::fs::remove_file(paths.downloads_dir.join(format!("{video_id}.{ext}")));
        }
        Err(AppError::internal(
            "yt-dlp finished but did not produce a playable M4A/MP3 audio file.",
        ))
    }
}

pub fn ffmpeg_args(paths: &AppPaths) -> Vec<OsString> {
    if let Some(value) = std::env::var_os("AURORA_FFMPEG_PATH") {
        if !value.is_empty() {
            return vec!["--ffmpeg-location".into(), value];
        }
    }
    if let Some((path, _source)) = resolve_ffmpeg_path(paths) {
        if let Some(dir) = path.parent() {
            return vec!["--ffmpeg-location".into(), dir.as_os_str().to_os_string()];
        }
    }
    Vec::new()
}

pub fn cookie_args() -> Vec<OsString> {
    match std::env::var_os("AURORA_YTDLP_COOKIES") {
        Some(value) if std::path::Path::new(&value).is_file() => {
            vec!["--cookies".into(), value]
        }
        _ => Vec::new(),
    }
}

pub async fn search_fallback(
    paths: &AppPaths,
    query: &str,
    limit: usize,
) -> AppResult<Vec<SearchResult>> {
    let mut args: Vec<OsString> = [
        "--dump-single-json",
        "--flat-playlist",
        "--no-warnings",
        "--skip-download",
        "--playlist-end",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.push(limit.to_string().into());
    args.push(format!("ytsearch{limit}:{query}").into());
    args.extend(cookie_args());

    let stdout = run_ytdlp(paths, &args, Duration::from_secs(45)).await?;
    let value: serde_json::Value =
        serde_json::from_str(&stdout).map_err(|error| AppError::internal(error.to_string()))?;

    let entries = value
        .get("entries")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut results = Vec::new();
    for entry in entries {
        let id = entry
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let raw_title = entry
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if id.is_empty() || raw_title.is_empty() {
            continue;
        }
        let raw_author = entry
            .get("uploader")
            .or_else(|| entry.get("channel"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let author = clean_artist_name(raw_author, "Unknown artist");
        let thumbnail = entry
            .get("thumbnail")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                entry
                    .get("thumbnails")
                    .and_then(serde_json::Value::as_array)
                    .and_then(|items| items.last())
                    .and_then(|item| item.get("url"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        let duration = entry
            .get("duration")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
            .max(0.0) as u64;

        results.push(SearchResult {
            id: id.to_string(),
            title: clean_track_title(raw_title, &author),
            raw_title: Some(raw_title.to_string()),
            author,
            album: None,
            duration,
            thumbnail,
        });
    }

    Ok(results)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtDlpStatus {
    pub available: bool,
    pub source: Option<String>,
    pub version: Option<String>,
    pub error: Option<String>,
    pub path: Option<String>,
    pub ffmpeg_available: bool,
    pub ffmpeg_source: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub ffmpeg_path: Option<String>,
}

async fn ffmpeg_status_parts(paths: &AppPaths) -> (bool, Option<String>, Option<String>, Option<String>) {
    #[cfg(target_os = "android")]
    {
        let _ = paths;
        return (
            true,
            Some("native".to_string()),
            Some("not required".to_string()),
            None,
        );
    }
    #[cfg(not(target_os = "android"))]
    if let Some((path, source)) = resolve_ffmpeg_path(paths) {
        let version = run_collect(path.as_os_str(), &["-version".into()], Duration::from_secs(5))
            .await
            .ok()
            .filter(|(code, _, _)| *code == 0)
            .and_then(|(_, stdout, _)| stdout.lines().next().map(str::to_string))
            .map(|line| {
                // "ffmpeg version 6.1.1 ..." -> "6.1.1"
                line.split_whitespace().nth(2).unwrap_or(&line).to_string()
            });
        return (true, Some(source.to_string()), version, Some(path.to_string_lossy().to_string()));
    }
    (false, None, None, None)
}

pub async fn status(paths: &AppPaths) -> YtDlpStatus {
    // Unlike `resolve_ytdlp`, diagnostics must never trigger a network
    // download just because the user opened Settings or Marketplace.
    #[cfg(target_os = "android")]
    {
        let (ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path) =
            ffmpeg_status_parts(paths).await;
        if let Some(archive) = crate::backend::android_deps::installed_archive(paths) {
            let program = archive.into_os_string();
            if let Some(command) = test_command(&program, &[], "embedded-python").await {
                return available_status(
                    &command,
                    ffmpeg_available,
                    ffmpeg_source,
                    ffmpeg_version,
                    ffmpeg_path,
                )
                .await;
            }
        }
        return YtDlpStatus {
            available: false,
            source: None,
            version: None,
            error: Some(
                "yt-dlp is not installed. Open Marketplace → Plugins → yt-dlp → Install dependencies."
                    .to_string(),
            ),
            path: None,
            ffmpeg_available,
            ffmpeg_source,
            ffmpeg_version,
            ffmpeg_path,
        };
    }
    #[cfg(not(target_os = "android"))]
    {
    refresh_windows_path();
    let (ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path) =
        ffmpeg_status_parts(paths).await;

    for (candidate, source) in candidate_files(paths, "yt-dlp") {
        if !candidate.exists() {
            continue;
        }
        if let Some(command) = test_command(candidate.as_os_str(), &[], source).await {
            return available_status(&command, ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path).await;
        }
    }
    if let Some(path) = find_in_path(&executable_name("yt-dlp")) {
        if let Some(command) = test_command(path.as_os_str(), &[], "path").await {
            return available_status(&command, ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path).await;
        }
    }
    if let Some(command) = test_command(OsStr::new("yt-dlp"), &[], "path").await {
        return available_status(&command, ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path).await;
    }
    for python in ["python3", "python"] {
        let prefix = vec!["-m".into(), "yt_dlp".into()];
        if let Some(command) = test_command(OsStr::new(python), &prefix, "python-module").await {
            return available_status(&command, ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path).await;
        }
    }

    YtDlpStatus {
        available: false,
        source: None,
        version: None,
        error: Some(
            "yt-dlp was not found. Use Install Dependencies in the YouTube Downloader plugin or set AURORA_YTDLP_PATH."
                .to_string(),
        ),
        path: None,
        ffmpeg_available,
        ffmpeg_source,
        ffmpeg_version,
        ffmpeg_path,
    }
    }
}

pub async fn install_or_update(paths: &AppPaths) -> AppResult<YtDlpStatus> {
    #[cfg(target_os = "android")]
    {
        crate::backend::android_deps::install(paths, &|_| {})
            .await
            .map_err(AppError::internal)?;
        return Ok(status(paths).await);
    }
    #[cfg(not(target_os = "android"))]
    {
    let command = download_binary(paths, true).await?;
    *RESOLVED.write().await = Some(command.clone());
    let (ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path) =
        ffmpeg_status_parts(paths).await;
    Ok(available_status(&command, ffmpeg_available, ffmpeg_source, ffmpeg_version, ffmpeg_path).await)
    }
}

async fn available_status(
    command: &YtDlpCommand,
    ffmpeg_available: bool,
    ffmpeg_source: Option<String>,
    ffmpeg_version: Option<String>,
    ffmpeg_path: Option<String>,
) -> YtDlpStatus {
    let mut args = command.prefix_args.clone();
    args.push("--version".into());
    let version = run_collect(command.program.as_os_str(), &args, VERSION_TIMEOUT)
        .await
        .ok()
        .map(|(_, stdout, _)| stdout.trim().to_string())
        .filter(|value| !value.is_empty());
    YtDlpStatus {
        available: true,
        source: Some(command.source.clone()),
        version,
        error: None,
        path: if command.prefix_args.is_empty() {
            Some(command.program.to_string_lossy().to_string())
        } else {
            None
        },
        ffmpeg_available,
        ffmpeg_source,
        ffmpeg_version,
        ffmpeg_path,
    }
}

pub(crate) async fn reset_resolution_cache() {
    // Called from async installer after replacing binaries.
    *RESOLVED.write().await = None;
}

#[cfg(test)]
mod tests {
    use super::{is_valid_audio_file, run_collect, temporary_binary_path};
    use std::path::PathBuf;

    #[test]
    fn temporary_binary_keeps_windows_executable_extension() {
        let destination = PathBuf::from("C:/Program Files/Aurora/yt-dlp.exe");
        let temporary = temporary_binary_path(&destination);
        assert_eq!(temporary.parent(), destination.parent());
        assert!(
            temporary
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".exe"))
        );
    }

    #[test]
    fn incomplete_download_is_not_accepted_as_a_cached_track() {
        let root =
            std::env::temp_dir().join(format!("aurora-ytdlp-cache-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create temp directory");
        let partial = root.join("video.mp3");
        std::fs::write(&partial, b"partial download").expect("write partial file");

        assert!(!is_valid_audio_file(&partial));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn subprocess_keeps_unicode_paths_and_spaced_arguments() {
        use super::VERSION_TIMEOUT;
        use std::ffi::OsString;
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!("aurora-ytdlp-args-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create temp directory");
        let program = root.join("yt-dlp 测试");
        std::fs::write(&program, "#!/bin/sh\nprintf '%s' \"$1\"\n").expect("write script");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
            .expect("make script executable");
        let argument = OsString::from("C:/Music/東京 Song/audio.mp3");
        let (code, stdout, stderr) = run_collect(program.as_os_str(), &[argument], VERSION_TIMEOUT)
            .await
            .expect("execute test command");

        assert_eq!(code, 0, "{stderr}");
        assert_eq!(stdout, "C:/Music/東京 Song/audio.mp3");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod live_tests {
    use super::status;
    use crate::backend::storage::paths::AppPaths;

    #[tokio::test]
    #[ignore = "requires network access and an installed yt-dlp binary"]
    async fn live_ytdlp_search_fallback() {
        let root =
            std::env::temp_dir().join(format!("aurora-ytdlp-search-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::from_root(root.clone()).expect("paths");
        let results = super::search_fallback(&paths, "Linked Horizon", 3)
            .await
            .expect("fallback search");
        assert!(!results.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[ignore = "downloads a short YouTube video and requires network + ffmpeg"]
    async fn live_ytdlp_download() {
        let root =
            std::env::temp_dir().join(format!("aurora-ytdlp-download-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::from_root(root.clone()).expect("paths");
        // "Me at the zoo" is 19 seconds long and safe for a download test.
        let file = super::download_audio(&paths, "jNQXAC9IVRw")
            .await
            .expect("download audio");
        assert!(file.is_file());
        assert!(std::fs::metadata(&file).unwrap().len() > 1000);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[ignore = "requires an installed yt-dlp binary"]
    async fn live_ytdlp_status() {
        let root = std::env::temp_dir().join(format!("aurora-ytdlp-live-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::from_root(root.clone()).expect("paths");
        let status = status(&paths).await;
        assert!(status.available, "yt-dlp missing: {:?}", status.error);
        assert!(status.version.is_some());
        std::fs::remove_dir_all(root).unwrap();
    }
}
