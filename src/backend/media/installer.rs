use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::backend::error::{AppError, AppResult};
use crate::backend::media::ytdlp;
use crate::backend::process::HideConsole;


type Progress = Arc<dyn Fn(String) + Send + Sync>;

fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

fn arch_name() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "arm") {
        "arm"
    } else {
        "x86_64"
    }
}

fn which(program: &str) -> Option<PathBuf> {
    ytdlp::find_in_path(&ytdlp::executable_name(program))
}

fn linux_manager() -> Option<&'static str> {
    ["pacman", "apt-get", "dnf", "zypper", "apk", "xbps-install"]
        .into_iter()
        .find(|manager| which(manager).is_some())
}

fn macos_brew() -> Option<&'static str> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .find(|path| Path::new(path).is_file())
}

fn windows_winget() -> bool {
    which("winget").is_some()
}

fn python_command() -> Option<(&'static str, Vec<&'static str>)> {
    if which("python3").is_some() {
        return Some(("python3", vec![]));
    }
    if which("python").is_some() {
        return Some(("python", vec![]));
    }
    if cfg!(target_os = "windows") && which("py").is_some() {
        return Some(("py", vec![]));
    }
    None
}

fn linux_system_args(manager: &str) -> Vec<String> {
    let args: Vec<&str> = match manager {
        "pacman" => vec!["-S", "--needed", "--noconfirm", "yt-dlp", "ffmpeg"],
        "apt-get" => vec![
            "env",
            "DEBIAN_FRONTEND=noninteractive",
            "apt-get",
            "install",
            "-y",
            "yt-dlp",
            "ffmpeg",
        ],
        "dnf" => vec!["install", "-y", "yt-dlp", "ffmpeg"],
        "zypper" => vec!["--non-interactive", "install", "yt-dlp", "ffmpeg"],
        "apk" => vec!["add", "yt-dlp", "ffmpeg"],
        "xbps-install" => vec!["-Sy", "yt-dlp", "ffmpeg"],
        _ => vec![],
    };
    args.into_iter().map(str::to_string).collect()
}

fn ffmpeg_asset() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "ffmpeg-win32-x64"
    }
    #[cfg(target_os = "macos")]
    {
        if cfg!(target_arch = "aarch64") {
            "ffmpeg-darwin-arm64"
        } else {
            "ffmpeg-darwin-x64"
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if cfg!(target_arch = "aarch64") {
            "ffmpeg-linux-arm64"
        } else if cfg!(target_arch = "arm") {
            "ffmpeg-linux-arm"
        } else {
            "ffmpeg-linux-x64"
        }
    }
}

fn ffmpeg_download_url() -> String {
    format!(
        "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/{}",
        ffmpeg_asset()
    )
}

fn managed_ffmpeg_path(paths: &crate::backend::storage::paths::AppPaths) -> PathBuf {
    paths.bin_dir.join(ytdlp::executable_name("ffmpeg"))
}

async fn clear_macos_quarantine(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("xattr")
            .args(["-d", "com.apple.quarantine"])
            .arg(path)
            .status()
            .await;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
    }
}

async fn run_streaming(
    program: &str,
    args: &[String],
    timeout_secs: u64,
    progress: &Progress,
    display: &str,
) -> Result<(), String> {
    progress(format!("$ {display}"));
    let mut command = Command::new(program);
    command
        .hide_console()
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not start {program}: {error}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let progress_out = progress.clone();
    let out_task = tokio::spawn(async move {
        if let Some(stdout) = stdout {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if !line.trim().is_empty() {
                    progress_out(line);
                }
            }
        }
    });
    let progress_err = progress.clone();
    let err_task = tokio::spawn(async move {
        if let Some(stderr) = stderr {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if !line.trim().is_empty() {
                    progress_err(line);
                }
            }
        }
    });

    let status = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait())
        .await
        .map_err(|_| format!("{program} timed out after {timeout_secs}s"))?
        .map_err(|error| format!("{program} failed: {error}"))?;
    let _ = out_task.await;
    let _ = err_task.await;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} exited with code {}",
            status.code().unwrap_or(-1)
        ))
    }
}

async fn download_file(url: &str, destination: &Path, progress: &Progress, label: &str) -> Result<(), String> {
    progress(format!("Downloading {label}…"));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .user_agent(format!("AuroraMP/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Download failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Download failed: {error}"))?;
    let total = response.content_length();
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|error| error.to_string())?;
    }
    let tmp = destination.with_file_name(format!(
        ".{}.download-{}",
        destination
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file"),
        uuid::Uuid::new_v4()
    ));
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|error| error.to_string())?;
    let mut downloaded: u64 = 0;
    let mut last_report = 0u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Download interrupted: {error}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|error| error.to_string())?;
        downloaded += chunk.len() as u64;
        if let Some(total) = total.filter(|value| *value > 0) {
            let pct = (downloaded * 100 / total) as u64;
            if pct >= last_report + 10 || downloaded >= total {
                last_report = pct;
                progress(format!("  {label}: {pct}%"));
            }
        }
    }
    file.flush().await.map_err(|error| error.to_string())?;
    drop(file);
    if downloaded < 10_000 {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(format!("Downloaded {label} was unexpectedly small."));
    }
    if destination.exists() {
        let _ = tokio::fs::remove_file(destination).await;
    }
    tokio::fs::rename(&tmp, destination)
        .await
        .map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(destination, std::fs::Permissions::from_mode(0o755))
            .await
            .map_err(|error| error.to_string())?;
    }
    clear_macos_quarantine(destination).await;
    progress(format!("Installed {label} to {}", destination.display()));
    Ok(())
}

async fn ensure_managed_ffmpeg(
    paths: &crate::backend::storage::paths::AppPaths,
    progress: &Progress,
) -> Result<(), String> {
    if ytdlp::resolve_ffmpeg_path(paths).is_some() {
        progress("ffmpeg already available.".to_string());
        return Ok(());
    }
    let destination = managed_ffmpeg_path(paths);
    download_file(&ffmpeg_download_url(), &destination, progress, "ffmpeg").await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = tokio::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o755)).await;
    }
    Ok(())
}

async fn install_managed(paths: &crate::backend::storage::paths::AppPaths, progress: &Progress) -> Result<(), String> {
    progress("Installing managed yt-dlp into Aurora's bin directory…".to_string());
    ytdlp::install_or_update(paths)
        .await
        .map_err(|error| error.message)?;
    progress("yt-dlp installed.".to_string());
    ensure_managed_ffmpeg(paths, progress).await
}

async fn install_system_linux(progress: &Progress) -> Result<(), String> {
    let manager = linux_manager().ok_or_else(|| {
        "No supported system package manager detected (pacman, apt-get, dnf, zypper, apk, xbps-install).".to_string()
    })?;
    let args = linux_system_args(manager);
    let display = format!("pkexec {manager} {}", args.join(" "));
    progress("A system authorization prompt may appear.".to_string());
    run_streaming("pkexec", &args, 900, progress, &display).await?;
    Ok(())
}

async fn install_system_windows(progress: &Progress) -> Result<(), String> {
    let yt_args: Vec<String> = [
        "install",
        "--id",
        "yt-dlp.yt-dlp",
        "-e",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    run_streaming(
        "winget",
        &yt_args,
        900,
        progress,
        "winget install --id yt-dlp.yt-dlp -e --accept-package-agreements --accept-source-agreements",
    )
    .await?;
    let ff_args: Vec<String> = [
        "install",
        "--id",
        "Gyan.FFmpeg.Essentials",
        "-e",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    run_streaming(
        "winget",
        &ff_args,
        900,
        progress,
        "winget install --id Gyan.FFmpeg.Essentials -e --accept-package-agreements --accept-source-agreements",
    )
    .await?;
    Ok(())
}

async fn install_system_macos(progress: &Progress) -> Result<(), String> {
    let brew = macos_brew().ok_or_else(|| "Homebrew was not found at /opt/homebrew/bin/brew or /usr/local/bin/brew.".to_string())?;
    let args: Vec<String> = ["install", "yt-dlp", "ffmpeg"]
        .into_iter()
        .map(str::to_string)
        .collect();
    run_streaming(brew, &args, 900, progress, "brew install yt-dlp ffmpeg").await
}

async fn install_pip(progress: &Progress) -> Result<(), String> {
    let (python, _) = python_command()
        .ok_or_else(|| "Python was not found. Install Python or use Managed app-local installation.".to_string())?;
    let base: Vec<String> = ["-m", "pip", "install", "-U", "yt-dlp"]
        .into_iter()
        .map(str::to_string)
        .collect();
    let user_args: Vec<String> = if cfg!(target_os = "windows") {
        base.clone()
    } else {
        ["-m", "pip", "install", "-U", "--user", "yt-dlp"]
            .into_iter()
            .map(str::to_string)
            .collect()
    };
    let display = format!("{python} {}", user_args.join(" "));
    match run_streaming(python, &user_args, 600, progress, &display).await {
        Ok(()) => Ok(()),
        Err(error) if error.contains("externally-managed-environment") && !cfg!(target_os = "windows") => {
            progress("PEP 668 environment detected; retrying with --break-system-packages --user.".to_string());
            let retry: Vec<String> = [
                "-m",
                "pip",
                "install",
                "-U",
                "--user",
                "--break-system-packages",
                "yt-dlp",
            ]
            .into_iter()
            .map(str::to_string)
            .collect();
            let retry_display = format!("{python} {}", retry.join(" "));
            run_streaming(python, &retry, 600, progress, &retry_display).await
        }
        Err(error) => Err(error),
    }
}

pub fn is_flatpak_sandbox() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

pub fn recommended_method(flatpak: bool, system_available: bool) -> &'static str {
    if flatpak {
        "managed"
    } else if system_available {
        "system"
    } else {
        "managed"
    }
}

fn plan_json(paths: &crate::backend::storage::paths::AppPaths) -> Value {
    let os = os_name();
    let flatpak = is_flatpak_sandbox();
    let (recommended, system_available, system_label, system_commands) = match os {
        "linux" => {
            let manager = linux_manager();
            (
                if manager.is_some() { "system" } else { "managed" },
                manager.is_some(),
                "System package manager",
                manager
                    .map(|m| vec![format!("pkexec {m} {}", linux_system_args(m).join(" "))])
                    .unwrap_or_default(),
            )
        }
        "windows" => (
            if windows_winget() { "system" } else { "managed" },
            windows_winget(),
            "WinGet",
            vec![
                "winget install --id yt-dlp.yt-dlp -e --accept-package-agreements --accept-source-agreements".to_string(),
                "winget install --id Gyan.FFmpeg.Essentials -e --accept-package-agreements --accept-source-agreements".to_string(),
            ],
        ),
        _ => {
            let brew = macos_brew();
            (
                if brew.is_some() { "system" } else { "managed" },
                brew.is_some(),
                "Homebrew",
                vec!["brew install yt-dlp ffmpeg".to_string()],
            )
        }
    };
    let mut system_available = system_available && !flatpak;
    if flatpak { system_available = false; }
    let recommended = recommended_method(flatpak, system_available);
    let managed_commands = vec![
        "Download official yt-dlp release binary into <app_data>/bin".to_string(),
        format!("Download minimal static ffmpeg ({}) into <app_data>/bin", ffmpeg_asset()),
    ];
    let python_available = python_command().is_some();
    let pip_commands = vec![
        if cfg!(target_os = "windows") {
            "python -m pip install -U yt-dlp".to_string()
        } else {
            "python3 -m pip install -U --user yt-dlp (retries with --break-system-packages on PEP 668)".to_string()
        },
        "If ffmpeg is missing, install the managed static ffmpeg binary".to_string(),
    ];
    let methods = vec![
        json!({
            "id": "system",
            "label": system_label,
            "available": system_available,
            "recommended": recommended == "system",
            "installs": ["yt-dlp", "ffmpeg"],
            "description": if system_available {
                "Install through the system package manager (may prompt for admin authorization)."
            } else {
                "No system package manager was detected on this machine."
            },
            "commands": system_commands,
        }),
        json!({
            "id": "managed",
            "label": "Managed app-local (no root/admin)",
            "available": true,
            "recommended": recommended == "managed",
            "installs": ["yt-dlp", "ffmpeg"],
            "description": "Download official yt-dlp and a compact static ffmpeg into Aurora's own bin folder.",
            "commands": managed_commands,
        }),
        json!({
            "id": "pip",
            "label": "Python pip",
            "available": python_available,
            "recommended": false,
            "installs": ["yt-dlp", "ffmpeg (managed fallback)"],
            "description": "Install/update yt-dlp with Python pip. ffmpeg is installed via the managed static binary if missing.",
            "commands": pip_commands,
        }),
    ];
    json!({
        "os": os,
        "arch": arch_name(),
        "flatpak": flatpak,
        "recommended": recommended,
        "binDir": paths.bin_dir.to_string_lossy(),
        "ffmpegAsset": ffmpeg_asset(),
        "methods": methods,
    })
}

pub async fn dependency_install_plan(paths: &crate::backend::storage::paths::AppPaths) -> AppResult<Value> {
    let status = ytdlp::status(paths).await;
    let plan = plan_json(paths);
    Ok(json!({ "plan": plan, "status": status }))
}

pub async fn install_dependencies(
    paths: &crate::backend::storage::paths::AppPaths,
    method: String,
    progress: &Progress,
) -> AppResult<Value> {
    if is_flatpak_sandbox() && method == "system" {
        return Err(crate::backend::error::AppError::bad_request(
            "System package managers are unavailable inside the Flatpak sandbox. Use the Managed app-local installer instead.",
        ));
    }
    let paths = paths.clone();
    progress(format!("Starting dependency install using method: {method}"));
    let result = match method.as_str() {
        "system" => match os_name() {
            "linux" => install_system_linux(progress).await,
            "windows" => install_system_windows(progress).await,
            _ => install_system_macos(progress).await,
        },
        "managed" => install_managed(&paths, progress).await,
        "pip" => {
            let result = install_pip(progress).await;
            match result {
                Ok(()) => ensure_managed_ffmpeg(&paths, progress).await,
                Err(error) => Err(error),
            }
        }
        other => Err(format!("Unknown install method: {other}")),
    };

    if let Err(error) = result {
        progress(format!("Install failed: {error}"));
        let plan = plan_json(&paths);
        return Err(AppError::unavailable(error).with_details_if_any(plan));
    }

    ytdlp::reset_resolution_cache().await;
    let status = ytdlp::status(&paths).await;
    let plan = plan_json(&paths);
    progress("Dependency install finished.".to_string());
    if !status.available || !status.ffmpeg_available {
        let missing = [
            (!status.available).then_some("yt-dlp"),
            (!status.ffmpeg_available).then_some("ffmpeg"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" and ");
        return Err(AppError::unavailable(format!(
            "Install finished but {missing} could not be detected. Try Re-check or use a manual command fallback."
        )).with_details_if_any(plan));
    }
    Ok(json!({ "ok": true, "status": status, "plan": plan }))
}

trait AppendDetails {
    fn with_details_if_any(self, plan: Value) -> Self;
}
impl AppendDetails for AppError {
    fn with_details_if_any(mut self, plan: Value) -> Self {
        if let Some(details) = plan.get("methods").and_then(Value::as_array) {
            let commands: Vec<String> = details
                .iter()
                .filter_map(|method| method.get("commands").and_then(Value::as_array))
                .flat_map(|commands| commands.iter().filter_map(Value::as_str))
                .map(str::to_string)
                .collect();
            if !commands.is_empty() {
                self.message = format!(
                    "{} Manual fallback: {}",
                    self.message,
                    commands.join(" | ")
                );
            }
        }
        self
    }
}

#[cfg(test)]
mod flatpak_tests {
    use super::recommended_method;
    #[test]
    fn flatpak_recommends_managed_installer() {
        assert_eq!(recommended_method(true, true), "managed");
        assert_eq!(recommended_method(true, false), "managed");
        assert_eq!(recommended_method(false, true), "system");
        assert_eq!(recommended_method(false, false), "managed");
    }
}
