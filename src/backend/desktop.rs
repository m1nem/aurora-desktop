use std::path::PathBuf;
use std::process::Command;
use serde::Serialize;
pub const DESKTOP_ID: &str = "app.auroramp.desktop.desktop";
const MIMES: [&str; 9] = ["audio/mpeg","audio/flac","audio/ogg","audio/wav","audio/x-wav","audio/mp4","audio/aac","audio/opus","audio/webm"];
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all="camelCase")]
pub struct DesktopStatus { pub desktop_file: String, pub desktop_file_exists: bool, pub default_mpeg: Option<String>, pub is_default: bool }
fn apps_dir() -> PathBuf {
    std::env::var("XDG_DATA_HOME").ok().filter(|v| !v.trim().is_empty()).map(PathBuf::from).or_else(dirs::data_dir).unwrap_or_else(|| PathBuf::from(".")).join("applications")
}
fn desktop_file() -> PathBuf { apps_dir().join(DESKTOP_ID) }
fn query_default(mime: &str) -> Option<String> {
    let out=Command::new("xdg-mime").args(["query","default",mime]).output().ok()?;
    if !out.status.success(){return None;} let v=String::from_utf8_lossy(&out.stdout).trim().to_string(); if v.is_empty(){None}else{Some(v)}
}
pub fn status() -> DesktopStatus { let d=desktop_file(); let def=query_default("audio/mpeg"); DesktopStatus{desktop_file:d.to_string_lossy().to_string(),desktop_file_exists:d.is_file(),is_default:def.as_deref()==Some(DESKTOP_ID),default_mpeg:def} }
pub fn set_default_player(data_dir: &std::path::Path) -> Result<DesktopStatus,String> {
    let desktop=desktop_file(); if let Some(p)=desktop.parent(){std::fs::create_dir_all(p).map_err(|e|e.to_string())?;}
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let icon=data_dir.join("auroramp.png"); if !icon.is_file(){ std::fs::create_dir_all(data_dir).ok(); let _=crate::backend::storage::write_private(&icon, include_bytes!("../assets/icons/icon.png")); }
    let entry=format!("[Desktop Entry]\nType=Application\nName=AuroraMP\nGenericName=Music Player\nComment=Native pure-Rust desktop music player\nExec=\"{}\" %U\nTryExec={}\nIcon={}\nTerminal=false\nCategories=AudioVideo;Audio;Player;\nMimeType={};\nStartupWMClass=app.auroramp.desktop\n",exe.display(),exe.display(),icon.display(),MIMES.join(";"));
    crate::backend::storage::write_private(&desktop,entry.as_bytes()).map_err(|e|e.to_string())?;
    if let Some(p)=desktop.parent(){let _=Command::new("update-desktop-database").arg(p).status();}
    for mime in MIMES { let st=Command::new("xdg-mime").args(["default",DESKTOP_ID,mime]).status().map_err(|e| format!("xdg-mime unavailable: {e}"))?; if !st.success(){return Err(format!("Could not set handler for {mime}"));} }
    Ok(status())
}
