//! Native OS media controls (MPRIS2 on Linux, SMTC on Windows, Now Playing on macOS).
//!
//! Uses `souvlaki` with the pure-Rust `zbus` backend so Linux builds do not
//! require `libdbus-dev` or systemd. All updates flow through a single worker
//! channel and failures are logged instead of interrupting playback.

use std::ffi::c_void;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use serde_json::{Value, json};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
    PlatformConfig, SeekDirection,
};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{AppError, AppResult};

const DBUS_NAME: &str = "auroramp";
const DISPLAY_NAME: &str = "AuroraMP";

#[derive(Debug, Clone)]
enum MediaUpdate {
    Metadata {
        title: String,
        artist: String,
        album: Option<String>,
        duration_secs: Option<f64>,
        cover_url: Option<String>,
    },
    ClearMetadata,
    Playback {
        state: String,
        position_secs: f64,
    },
    Volume(f64),
    Shutdown,
}

#[derive(Clone)]
pub struct MediaControlsHandle {
    sender: Sender<MediaUpdate>,
}

impl MediaControlsHandle {
    pub fn spawn(app: AppHandle, hwnd: Option<usize>) -> Self {
        let (sender, receiver) = mpsc::channel::<MediaUpdate>();

        #[cfg(target_os = "macos")]
        {
            // AppKit/MediaPlayer require setup and updates on the main thread.
            let app_for_events = app.clone();
            let controls = std::sync::Arc::new(std::sync::Mutex::new(
                MediaControls::new(PlatformConfig {
                    display_name: DISPLAY_NAME,
                    dbus_name: DBUS_NAME,
                    hwnd: None,
                })
                .ok(),
            ));
            if let Ok(mut guard) = controls.lock() {
                if let Some(control) = guard.as_mut() {
                    let event_app = app_for_events.clone();
                    if let Err(error) = control.attach(move |event| {
                        handle_media_event(&event_app, event);
                    }) {
                        log::warn!("OS media controls attach failed: {error}");
                    }
                }
            }
            std::thread::Builder::new()
                .name("aurora-media-controls".to_string())
                .spawn(move || loop {
                    let update = match receiver.recv_timeout(Duration::from_secs(2)) {
                        Ok(update) => update,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    {
                        if matches!(update, MediaUpdate::Shutdown) {
                            let control = controls.clone();
                            let _ = app.run_on_main_thread(move || {
                                if let Ok(mut guard) = control.lock() {
                                    if let Some(control) = guard.as_mut() {
                                        let _ = control.set_playback(MediaPlayback::Stopped);
                                        let _ = control.set_metadata(MediaMetadata::default());
                                        let _ = control.detach();
                                    }
                                    *guard = None;
                                }
                            });
                            break;
                        }
                        let control = controls.clone();
                        let _ = app.run_on_main_thread(move || {
                            if let Ok(mut guard) = control.lock() {
                                if let Some(control) = guard.as_mut() {
                                    apply_update(control, update);
                                }
                            }
                        });
                    }
                })
                .ok();
        }

        #[cfg(not(target_os = "macos"))]
        {
            std::thread::Builder::new()
                .name("aurora-media-controls".to_string())
                .spawn(move || {
                    let event_app = app.clone();
                    let mut controls = match MediaControls::new(PlatformConfig {
                        display_name: DISPLAY_NAME,
                        dbus_name: DBUS_NAME,
                        hwnd: hwnd.map(|value| value as *mut c_void),
                    }) {
                        Ok(controls) => controls,
                        Err(error) => {
                            log::error!("OS media controls unavailable: {error}");
                            eprintln!("AuroraMP: OS media controls unavailable: {error}");
                            // Keep draining updates quietly so shutdown never blocks.
                            loop {
                                match receiver.recv_timeout(Duration::from_secs(2)) {
                                    Ok(MediaUpdate::Shutdown) => break,
                                    Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => continue,
                                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                }
                            }
                            return;
                        }
                    };
                    if let Err(error) = controls.attach(move |event| {
                        handle_media_event(&event_app, event);
                    }) {
                        log::error!("OS media controls attach failed: {error}");
                        eprintln!("AuroraMP: OS media controls attach failed: {error}");
                    } else {
                        log::info!("OS media controls attached (MPRIS name org.mpris.MediaPlayer2.{DBUS_NAME})");
                    }
                    loop {
                        let update = match receiver.recv_timeout(Duration::from_secs(2)) {
                            Ok(update) => update,
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        };
                        if matches!(update, MediaUpdate::Shutdown) {
                            apply_update(&mut controls, &MediaUpdate::Playback {
                                state: "stopped".to_string(),
                                position_secs: 0.0,
                            });
                            apply_update(&mut controls, &MediaUpdate::ClearMetadata);
                            let _ = controls.detach();
                            log::info!("OS media controls detached");
                            break;
                        }
                        apply_update(&mut controls, &update);
                    }
                })
                .ok();
        }

        Self { sender }
    }

    fn update(&self, update: MediaUpdate) {
        let _ = self.sender.send(update);
    }

    pub fn shutdown(&self) {
        let _ = self.sender.send(MediaUpdate::Shutdown);
    }
}

fn apply_update(controls: &mut MediaControls, update: &MediaUpdate) {
    let result = match update {
        MediaUpdate::Metadata {
            title,
            artist,
            album,
            duration_secs,
            cover_url,
        } => controls.set_metadata(MediaMetadata {
            title: Some(title),
            artist: Some(artist),
            album: album.as_deref(),
            duration: duration_secs
                .filter(|value| *value > 0.0)
                .map(Duration::from_secs_f64),
            cover_url: cover_url.as_deref(),
        }),
        MediaUpdate::ClearMetadata => controls.set_metadata(MediaMetadata::default()),
        MediaUpdate::Playback {
            state,
            position_secs,
        } => {
            let position = Duration::from_secs_f64(position_secs.max(0.0));
            let playback = match state.as_str() {
                "playing" => MediaPlayback::Playing {
                    progress: Some(MediaPosition(position)),
                },
                "paused" => MediaPlayback::Paused {
                    progress: Some(MediaPosition(position)),
                },
                _ => MediaPlayback::Stopped,
            };
            controls.set_playback(playback)
        }
        MediaUpdate::Volume(volume) => {
            #[cfg(target_os = "linux")]
            {
                controls.set_volume(volume.clamp(0.0, 1.0))
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = volume;
                Ok(())
            }
        }
        MediaUpdate::Shutdown => Ok(()),
    };
    if let Err(error) = result {
        log::warn!("OS media control update failed: {error}");
    }
}

fn handle_media_event(app: &AppHandle, event: MediaControlEvent) {
    let (name, position, volume): (&str, Option<f64>, Option<f64>) = match event {
        MediaControlEvent::Play => ("play", None, None),
        MediaControlEvent::Pause => ("pause", None, None),
        MediaControlEvent::Toggle => ("toggle", None, None),
        MediaControlEvent::Next => ("next", None, None),
        MediaControlEvent::Previous => ("previous", None, None),
        MediaControlEvent::Stop => ("stop", None, None),
        MediaControlEvent::Seek(direction) => match direction {
            SeekDirection::Forward => ("seek-forward", Some(10.0), None),
            SeekDirection::Backward => ("seek-backward", Some(-10.0), None),
        },
        MediaControlEvent::SeekBy(direction, duration) => {
            let secs = duration.as_secs_f64();
            match direction {
                SeekDirection::Forward => ("seek-forward", Some(secs), None),
                SeekDirection::Backward => ("seek-backward", Some(-secs), None),
            }
        }
        MediaControlEvent::SetPosition(position) => {
            ("set-position", Some(position.0.as_secs_f64()), None)
        }
        MediaControlEvent::SetVolume(value) => ("set-volume", None, Some(value)),
        MediaControlEvent::Raise => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            ("raise", None, None)
        }
        MediaControlEvent::Quit => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            }
            ("quit", None, None)
        }
        MediaControlEvent::OpenUri(_) => return,
    };

    let payload = json!({
        "event": name,
        "position": position,
        "volume": volume,
    });
    if let Err(error) = app.emit("media-control", payload) {
        log::debug!("Could not emit media-control event: {error}");
    }
}

#[tauri::command]
pub fn media_controls_update(
    state: tauri::State<'_, MediaControlsHandle>,
    payload: Value,
) -> AppResult<Value> {
    let Some(object) = payload.as_object() else {
        return Err(AppError::bad_request("Invalid media controls payload."));
    };

    if let Some(metadata) = object.get("metadata") {
        if metadata.is_null() {
            state.update(MediaUpdate::ClearMetadata);
        } else if let Some(meta) = metadata.as_object() {
            let title = meta
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Unknown title")
                .to_string();
            let artist = meta
                .get("artist")
                .and_then(Value::as_str)
                .unwrap_or("Unknown artist")
                .to_string();
            state.update(MediaUpdate::Metadata {
                title,
                artist,
                album: meta
                    .get("album")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                duration_secs: meta.get("duration").and_then(Value::as_f64),
                cover_url: meta
                    .get("coverUrl")
                    .and_then(Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .map(str::to_string),
            });
        }
    }

    if let Some(playback) = object.get("playback").and_then(Value::as_object) {
        let playback_state = playback
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("stopped")
            .to_string();
        let position_secs = playback
            .get("position")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let _duration_secs = playback.get("duration").and_then(Value::as_f64);
        state.update(MediaUpdate::Playback {
            state: playback_state,
            position_secs,
        });
    }

    if let Some(volume) = object.get("volume").and_then(Value::as_f64) {
        state.update(MediaUpdate::Volume(volume));
    }

    Ok(json!({ "ok": true }))
}
