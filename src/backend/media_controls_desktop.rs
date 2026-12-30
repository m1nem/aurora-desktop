//! Native OS media controls (MPRIS2 on Linux, SMTC on Windows, Now Playing on macOS).
//!
//! Keeps the `souvlaki` worker and its D-Bus registration alive for the full
//! application lifetime. Media key events are appended to a shared queue that
//! the iced subscription drains on its next tick.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
    PlatformConfig, SeekDirection,
};

const DBUS_NAME: &str = "auroramp";
const DISPLAY_NAME: &str = "AuroraMP";

#[cfg(target_os = "linux")]
fn mpris_name_owned(name: &str) -> bool {
    use zbus::blocking::{fdo::DBusProxy, Connection};
    use zbus::names::BusName;
    let Ok(connection) = Connection::session() else {
        return false;
    };
    let Ok(proxy) = DBusProxy::new(&connection) else {
        return false;
    };
    let Ok(bus_name) = BusName::try_from(name) else {
        return false;
    };
    proxy.name_has_owner(bus_name).unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
fn mpris_name_owned(_name: &str) -> bool {
    false
}

#[derive(Debug, Clone, PartialEq)]
pub enum MediaEvent {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SeekForward(f64),
    SeekBackward(f64),
    SetPosition(f64),
    SetVolume(f64),
    RemoteVolumeStep(f32),
    Raise,
    Quit,
}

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
    Playback { state: String, position_secs: f64 },
    Volume(f64),
    AttachHwnd(usize),
    Shutdown,
}

#[derive(Clone)]
pub struct MediaControlsHandle {
    sender: Sender<MediaUpdate>,
    events: Arc<Mutex<VecDeque<MediaEvent>>>,
}

impl MediaControlsHandle {
    pub fn spawn(hwnd: Option<usize>) -> Self {
        let (sender, receiver) = mpsc::channel::<MediaUpdate>();
        let events: Arc<Mutex<VecDeque<MediaEvent>>> = Arc::new(Mutex::new(VecDeque::new()));
        let thread_events = Arc::clone(&events);

        std::thread::Builder::new()
            .name("aurora-media-controls".to_string())
            .spawn(move || {
                if mpris_name_owned(&format!("org.mpris.MediaPlayer2.{DBUS_NAME}")) {
                    log::info!(
                        "OS media controls skipped: org.mpris.MediaPlayer2.{DBUS_NAME} is already registered"
                    );
                    while let Ok(update) = receiver.recv_timeout(Duration::from_secs(2)) {
                        if matches!(update, MediaUpdate::Shutdown) {
                            break;
                        }
                    }
                    return;
                }
                #[cfg(windows)]
                let mut backlog: VecDeque<MediaUpdate> = VecDeque::new();
                #[cfg(windows)]
                let configured_hwnd = match hwnd {
                    Some(value) => Some(value),
                    None => match wait_for_windows_hwnd(&receiver, &mut backlog) {
                        Some(value) => Some(value),
                        None => {
                            log::error!(
                                "OS media controls unavailable: no window handle was provided for Windows SMTC"
                            );
                            while let Ok(update) = receiver.recv_timeout(Duration::from_secs(2)) {
                                if matches!(update, MediaUpdate::Shutdown) {
                                    break;
                                }
                            }
                            return;
                        }
                    },
                };
                #[cfg(not(windows))]
                let configured_hwnd = hwnd;

                let mut controls = match MediaControls::new(PlatformConfig {
                    display_name: DISPLAY_NAME,
                    dbus_name: DBUS_NAME,
                    hwnd: configured_hwnd.map(|value| value as *mut c_void),
                }) {
                    Ok(controls) => controls,
                    Err(error) => {
                        log::error!("OS media controls unavailable: {error}");
                        eprintln!("AuroraMP: OS media controls unavailable: {error}");
                        while let Ok(update) = receiver.recv_timeout(Duration::from_secs(2)) {
                            if matches!(update, MediaUpdate::Shutdown) {
                                break;
                            }
                        }
                        return;
                    }
                };

                let push_events = Arc::clone(&thread_events);
                if let Err(error) = controls.attach(move |event: MediaControlEvent| {
                    let mapped = match event {
                        MediaControlEvent::Play => MediaEvent::Play,
                        MediaControlEvent::Pause => MediaEvent::Pause,
                        MediaControlEvent::Toggle => MediaEvent::Toggle,
                        MediaControlEvent::Next => MediaEvent::Next,
                        MediaControlEvent::Previous => MediaEvent::Previous,
                        MediaControlEvent::Stop => MediaEvent::Stop,
                        MediaControlEvent::Seek(direction) => match direction {
                            SeekDirection::Forward => MediaEvent::SeekForward(10.0),
                            SeekDirection::Backward => MediaEvent::SeekBackward(-10.0),
                        },
                        MediaControlEvent::SeekBy(direction, duration) => {
                            let secs = duration.as_secs_f64();
                            match direction {
                                SeekDirection::Forward => MediaEvent::SeekForward(secs),
                                SeekDirection::Backward => MediaEvent::SeekBackward(-secs),
                            }
                        }
                        MediaControlEvent::SetPosition(position) => {
                            MediaEvent::SetPosition(position.0.as_secs_f64())
                        }
                        MediaControlEvent::SetVolume(value) => MediaEvent::SetVolume(value),
                        MediaControlEvent::Raise => MediaEvent::Raise,
                        MediaControlEvent::Quit => MediaEvent::Quit,
                        MediaControlEvent::OpenUri(_) => return,
                    };
                    if let Ok(mut queue) = push_events.lock() {
                        queue.push_back(mapped);
                    }
                }) {
                    log::error!("OS media controls attach failed: {error}");
                    eprintln!("AuroraMP: OS media controls attach failed: {error}");
                } else {
                    log::info!(
                        "OS media controls attached (MPRIS name org.mpris.MediaPlayer2.{DBUS_NAME})"
                    );
                }

                #[cfg(windows)]
                for pending in backlog {
                    if !matches!(pending, MediaUpdate::AttachHwnd(_) | MediaUpdate::Shutdown) {
                        apply_update(&mut controls, &pending);
                    }
                }

                let mut last_meta: Option<String> = None;
                let mut last_play: Option<String> = None;
                let mut last_vol: Option<i64> = None;
                loop {
                    let update = match receiver.recv_timeout(Duration::from_secs(2)) {
                        Ok(update) => update,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    if matches!(update, MediaUpdate::Shutdown) {
                        apply_update(
                            &mut controls,
                            &MediaUpdate::Playback {
                                state: "stopped".to_string(),
                                position_secs: 0.0,
                            },
                        );
                        apply_update(&mut controls, &MediaUpdate::ClearMetadata);
                        let _ = controls.detach();
                        log::info!("OS media controls detached");
                        break;
                    }
                    let duplicate = match &update {
                        MediaUpdate::Metadata { title, artist, album, duration_secs, cover_url } => {
                            let key = format!("{title}|{artist}|{album:?}|{duration_secs:?}|{cover_url:?}");
                            let dup = last_meta.as_deref() == Some(key.as_str());
                            last_meta = Some(key); dup
                        }
                        MediaUpdate::ClearMetadata => { let dup = last_meta.is_none(); last_meta = None; dup }
                        MediaUpdate::Playback { state, position_secs } => {
                            let key = format!("{state}|{}", (position_secs * 10.0).round() as i64);
                            let dup = last_play.as_deref() == Some(key.as_str());
                            last_play = Some(key); dup
                        }
                        MediaUpdate::Volume(v) => { let key=(v.clamp(0.0,1.5)*100.0).round() as i64; let dup=last_vol==Some(key); last_vol=Some(key); dup }
                        MediaUpdate::AttachHwnd(_) => true,
                        MediaUpdate::Shutdown => false,
                    };
                    if duplicate { continue; }
                    apply_update(&mut controls, &update);
                }
            })
            .expect("failed to spawn Aurora media controls thread");

        Self { sender, events }
    }

    pub fn drain_events(&self) -> Vec<MediaEvent> {
        if let Ok(mut queue) = self.events.lock() {
            queue.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    fn update(&self, update: MediaUpdate) {
        let _ = self.sender.send(update);
    }

    pub fn set_metadata(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<f64>,
        cover_url: Option<&str>,
    ) {
        self.update(MediaUpdate::Metadata {
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.map(str::to_string),
            duration_secs,
            cover_url: cover_url.map(str::to_string),
        });
    }

    pub fn clear_metadata(&self) {
        self.update(MediaUpdate::ClearMetadata);
    }

    pub fn begin_track(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<f64>,
        cover_url: Option<&str>,
    ) -> u64 {
        self.set_metadata(title, artist, album, duration_secs, cover_url);
        0
    }

    pub fn seek(&self, position_secs: f64, playing: bool) {
        self.set_playback(if playing { "playing" } else { "paused" }, position_secs);
    }

    pub fn set_playback(&self, state: &str, position_secs: f64) {
        self.update(MediaUpdate::Playback {
            state: state.to_string(),
            position_secs,
        });
    }

    pub fn set_volume(&self, volume: f64) {
        self.update(MediaUpdate::Volume(volume));
    }

    pub fn set_artwork(&self, _art_path: Option<&str>) {}

    pub fn set_accent(&self, _color: i32) {}

    /// Hands the native window handle to the Windows SMTC worker.
    pub fn attach_window(&self, hwnd: usize) {
        let _ = self.sender.send(MediaUpdate::AttachHwnd(hwnd));
    }

    pub fn shutdown(&self) {
        let _ = self.sender.send(MediaUpdate::Shutdown);
    }
}

// Keep the D-Bus controls alive even if the application state is dropped; the
// worker thread owns the `MediaControls` instance until a Shutdown message.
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
        MediaUpdate::AttachHwnd(_) | MediaUpdate::Shutdown => Ok(()),
    };
    if let Err(error) = result {
        log::warn!("OS media control update failed: {error}");
    }
}

/// Waits for the iced window to hand over its native HWND on Windows.
///
/// `souvlaki` requires a valid HWND for System Media Transport Controls and
/// panics inside `MediaControls::new` when none is supplied. Updates that
/// arrive while waiting are buffered and replayed once the controls exist.
#[cfg(windows)]
fn wait_for_windows_hwnd(
    receiver: &mpsc::Receiver<MediaUpdate>,
    backlog: &mut VecDeque<MediaUpdate>,
) -> Option<usize> {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let now = std::time::Instant::now();
        if now >= deadline {
            log::warn!("timed out waiting for the AuroraMP window handle");
            return None;
        }
        let wait = (deadline - now).min(Duration::from_millis(100));
        match receiver.recv_timeout(wait) {
            Ok(MediaUpdate::AttachHwnd(hwnd)) => {
                log::info!("OS media controls received AuroraMP window handle 0x{hwnd:x}");
                return Some(hwnd);
            }
            Ok(MediaUpdate::Shutdown) => return None,
            Ok(update) => {
                if backlog.len() >= 128 {
                    backlog.pop_front();
                }
                backlog.push_back(update);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}
