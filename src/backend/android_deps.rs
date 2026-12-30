//! Runtime dependency management for Android.
//!
//! The base APK ships no `yt-dlp`. The "Install dependencies" flow downloads
//! the official pure-Python `yt-dlp` zipapp over HTTPS into app-private
//! storage, verifies its SHA-256 against the published `SHA2-256SUMS` asset,
//! atomically activates it read-only, and runs it inside the embedded Python
//! interpreter (Chaquopy). Writable storage is never `execve()`'d.
//!
//! `ffmpeg` is intentionally not bundled: Android 10+ SELinux/W^X forbids
//! executing native binaries from app storage. The Android download path asks
//! yt-dlp for native-playable M4A/MP3 audio directly (no ffmpeg postprocessor)
//! and playback uses `rodio`/`symphonia` (Oboe/AAudio output).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::backend::storage::paths::AppPaths;

pub const YTDLP_ASSET: &str = "yt-dlp";
const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp";
const YTDLP_SUMS_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
const YTDLP_LATEST_API: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";

pub const JS_RUNTIME_NOTE: &str = "YouTube currently requires a JavaScript challenge runtime (Deno/QuickJS) for some formats. This APK embeds only Python; yt-dlp may report that a JS runtime is needed for certain YouTube videos.";
pub const FFMPEG_NOTE: &str = "ffmpeg CLI is not bundled and cannot be executed from app storage on Android 17. Downloads request native M4A/MP3 audio directly and decode via rodio/symphonia (Oboe). A same-key-signed companion helper APK is scaffolded under android/ffmpeg-helper for optional native ffmpeg libraries.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepPhase {
    NotInstalled,
    Downloading,
    Verifying,
    Installed,
    UpdateAvailable,
    Removing,
    Error,
}

impl DepPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            DepPhase::NotInstalled => "not_installed",
            DepPhase::Downloading => "downloading",
            DepPhase::Verifying => "verifying",
            DepPhase::Installed => "installed",
            DepPhase::UpdateAvailable => "update_available",
            DepPhase::Removing => "removing",
            DepPhase::Error => "error",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DepPhase::NotInstalled => "Not installed",
            DepPhase::Downloading => "Downloading",
            DepPhase::Verifying => "Verifying",
            DepPhase::Installed => "Installed",
            DepPhase::UpdateAvailable => "Update available",
            DepPhase::Removing => "Removing",
            DepPhase::Error => "Error",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyStatus {
    pub phase: DepPhase,
    pub installed: bool,
    pub version: Option<String>,
    pub latest_version: Option<String>,
    pub size_bytes: u64,
    pub path: Option<String>,
    pub checksum: Option<String>,
    pub error: Option<String>,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub js_runtime_ready: bool,
    pub ffmpeg_mode: String,
}

impl Default for DependencyStatus {
    fn default() -> Self {
        Self {
            phase: DepPhase::NotInstalled,
            installed: false,
            version: None,
            latest_version: None,
            size_bytes: 0,
            path: None,
            checksum: None,
            error: None,
            received_bytes: 0,
            total_bytes: None,
            js_runtime_ready: false,
            ffmpeg_mode: "Native decoding (no ffmpeg CLI required)".to_string(),
        }
    }
}

impl DependencyStatus {
    pub fn status_text(&self) -> String {
        match self.phase {
            DepPhase::NotInstalled => "Not installed".to_string(),
            DepPhase::Downloading => {
                if let Some(total) = self.total_bytes.filter(|total| *total > 0) {
                    format!(
                        "Downloading ({:.1} / {:.1} MB)",
                        self.received_bytes as f64 / 1_048_576.0,
                        total as f64 / 1_048_576.0
                    )
                } else {
                    format!(
                        "Downloading ({:.1} MB)",
                        self.received_bytes as f64 / 1_048_576.0
                    )
                }
            }
            DepPhase::Verifying => "Verifying SHA-256".to_string(),
            DepPhase::Installed => format!(
                "Installed ({})",
                self.version.as_deref().unwrap_or("unknown version")
            ),
            DepPhase::UpdateAvailable => format!(
                "Update available ({})",
                self.latest_version.as_deref().unwrap_or("new release")
            ),
            DepPhase::Removing => "Removing".to_string(),
            DepPhase::Error => format!(
                "Error: {}",
                self.error.as_deref().unwrap_or("unknown error")
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub enum DepProgress {
    Phase(DepPhase),
    Bytes { received: u64, total: Option<u64> },
}

impl DepPhase {
    pub fn serialized(self) -> String {
        self.as_str().to_string()
    }
}

pub fn archive_path(paths: &AppPaths) -> PathBuf {
    paths.plugins_dir.join("yt-dlp").join("yt-dlp.zip")
}

pub fn installed_archive(paths: &AppPaths) -> Option<PathBuf> {
    let path = archive_path(paths);
    path.is_file().then_some(path)
}

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use futures_util::StreamExt;
    use sha2::{Digest, Sha256};

    fn http_client() -> Result<reqwest::Client, String> {
        reqwest::Client::builder()
            .user_agent(format!("AuroraMP-Android/{}", crate::theme::APP_VERSION))
            .timeout(std::time::Duration::from_secs(180))
            .build()
            .map_err(|error| format!("Could not initialize HTTP client: {error}"))
    }

    async fn fetch_latest_version() -> Result<Option<String>, String> {
        let response = http_client()?
            .get(YTDLP_LATEST_API)
            .send()
            .await
            .map_err(|error| format!("Could not check latest yt-dlp release: {error}"))?
            .error_for_status()
            .map_err(|error| format!("GitHub release check failed: {error}"))?;
        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|error| format!("Could not parse release metadata: {error}"))?;
        Ok(value
            .get("tag_name")
            .and_then(serde_json::Value::as_str)
            .map(|tag| tag.trim().trim_start_matches('v').to_string()))
    }

    async fn python_version(archive: &str) -> Result<String, String> {
        let archive = archive.to_string();
        tokio::task::spawn_blocking(move || crate::android_bridge::py_version(&archive))
            .await
            .map_err(|error| format!("Python version task failed: {error}"))?
    }

    pub async fn status(paths: &AppPaths, check_remote: bool) -> DependencyStatus {
        let mut out = DependencyStatus::default();
        let latest = if check_remote {
            fetch_latest_version().await.ok().flatten()
        } else {
            None
        };
        out.latest_version = latest.clone();
        let Some(archive) = installed_archive(paths) else {
            return out;
        };
        out.path = Some(archive.to_string_lossy().to_string());
        out.size_bytes = std::fs::metadata(&archive).map(|meta| meta.len()).unwrap_or(0);
        if let Ok(bytes) = std::fs::read(&archive) {
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            out.checksum = Some(hex::encode(hasher.finalize()));
        }
        match python_version(&archive.to_string_lossy()).await {
            Ok(version) => {
                let version = version.trim().to_string();
                out.installed = true;
                out.version = Some(version.clone());
                if let Some(latest) = latest {
                    if !latest.is_empty() && latest != version {
                        out.phase = DepPhase::UpdateAvailable;
                    } else {
                        out.phase = DepPhase::Installed;
                    }
                } else {
                    out.phase = DepPhase::Installed;
                }
            }
            Err(error) => {
                out.phase = DepPhase::Error;
                out.error = Some(format!("Installed archive could not be loaded: {error}"));
            }
        }
        out
    }

    fn parse_checksum(sums: &str, asset: &str) -> Option<String> {
        for line in sums.lines() {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next().unwrap_or("");
            if name.trim_start_matches('*') == asset && hash.len() == 64 {
                return Some(hash.to_ascii_lowercase());
            }
        }
        None
    }

    fn set_mode(path: &std::path::Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }

    pub async fn install(
        paths: &AppPaths,
        progress: &(dyn Fn(DepProgress) + Send + Sync),
    ) -> Result<DependencyStatus, String> {
        let client = http_client()?;
        progress(DepProgress::Phase(DepPhase::Verifying));
        let sums = client
            .get(YTDLP_SUMS_URL)
            .send()
            .await
            .map_err(|error| format!("Could not fetch yt-dlp checksums: {error}"))?
            .error_for_status()
            .map_err(|error| format!("Checksum download failed: {error}"))?
            .text()
            .await
            .map_err(|error| format!("Could not read checksum file: {error}"))?;
        let expected = parse_checksum(&sums, YTDLP_ASSET)
            .ok_or_else(|| "The published SHA2-256SUMS file did not contain yt-dlp.".to_string())?;

        progress(DepProgress::Phase(DepPhase::Downloading));
        let response = client
            .get(YTDLP_URL)
            .send()
            .await
            .map_err(|error| format!("Could not download yt-dlp: {error}"))?
            .error_for_status()
            .map_err(|error| format!("yt-dlp download failed: {error}"))?;
        let total = response.content_length();
        let mut received: u64 = 0;
        progress(DepProgress::Bytes {
            received: 0,
            total,
        });
        let mut bytes: Vec<u8> = Vec::with_capacity(total.unwrap_or(0) as usize);
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| format!("yt-dlp download interrupted: {error}"))?;
            bytes.extend_from_slice(&chunk);
            received += chunk.len() as u64;
            progress(DepProgress::Bytes {
                received,
                total,
            });
        }
        if bytes.len() < 100_000 {
            return Err("Downloaded yt-dlp archive was unexpectedly small.".to_string());
        }

        progress(DepProgress::Phase(DepPhase::Verifying));
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = hex::encode(hasher.finalize());
        if actual != expected {
            return Err(format!(
                "SHA-256 mismatch for yt-dlp (expected {expected}, got {actual}). Installation aborted."
            ));
        }

        let destination = archive_path(paths);
        let dir = destination
            .parent()
            .ok_or_else(|| "Invalid dependency destination".to_string())?
            .to_path_buf();
        std::fs::create_dir_all(&dir).map_err(|error| format!("Could not create dependency directory: {error}"))?;
        // Temporarily make the directory writable when replacing a read-only install.
        set_mode(&dir, 0o755);
        let tmp = dir.join(format!("yt-dlp.zip.tmp-{}", uuid::Uuid::new_v4()));
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&tmp)
                .map_err(|error| format!("Could not create temporary archive: {error}"))?;
            file.write_all(&bytes)
                .map_err(|error| format!("Could not write temporary archive: {error}"))?;
            file.sync_all()
                .map_err(|error| format!("Could not flush temporary archive: {error}"))?;
        }
        set_mode(&tmp, 0o444);
        if destination.exists() {
            let _ = std::fs::remove_file(&destination);
        }
        std::fs::rename(&tmp, &destination)
            .map_err(|error| format!("Could not activate verified yt-dlp archive: {error}"))?;
        set_mode(&destination, 0o444);
        set_mode(&dir, 0o555);

        // Verify the embedded Python interpreter can actually import it.
        let archive_string = destination.to_string_lossy().to_string();
        match python_version(&archive_string).await {
            Ok(version) if version.chars().any(|ch| ch.is_ascii_digit()) => {
                crate::backend::media::ytdlp::reset_resolution_cache().await;
                let mut status = status(paths, false).await;
                status.checksum = Some(actual);
                status.phase = if status.installed {
                    DepPhase::Installed
                } else {
                    DepPhase::Error
                };
                Ok(status)
            }
            Ok(other) => {
                let _ = remove_inner(paths);
                Err(format!("yt-dlp loaded but returned an invalid version: {other}"))
            }
            Err(error) => {
                let _ = remove_inner(paths);
                Err(format!("yt-dlp failed to load in embedded Python: {error}"))
            }
        }
    }

    fn remove_inner(paths: &AppPaths) -> Result<(), String> {
        let destination = archive_path(paths);
        if let Some(dir) = destination.parent() {
            if dir.exists() {
                set_mode(dir, 0o755);
                let _ = std::fs::remove_file(&destination);
                let _ = std::fs::remove_dir(dir);
            }
        }
        Ok(())
    }

    pub async fn remove(paths: &AppPaths) -> Result<DependencyStatus, String> {
        remove_inner(paths)?;
        crate::backend::media::ytdlp::reset_resolution_cache().await;
        Ok(status(paths, false).await)
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::*;

    pub async fn status(_paths: &AppPaths, _check_remote: bool) -> DependencyStatus {
        DependencyStatus {
            phase: DepPhase::Error,
            error: Some("Runtime dependency installation is only available on Android.".to_string()),
            ..Default::default()
        }
    }

    pub async fn install(
        _paths: &AppPaths,
        _progress: &(dyn Fn(DepProgress) + Send + Sync),
    ) -> Result<DependencyStatus, String> {
        Err("Runtime dependency installation is only available on Android.".to_string())
    }

    pub async fn remove(_paths: &AppPaths) -> Result<DependencyStatus, String> {
        Err("Runtime dependency management is only available on Android.".to_string())
    }
}

pub use imp::{install, remove, status};
