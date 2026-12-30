#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
pub mod android_bridge;
pub mod android_fonts;
pub mod backend;
pub mod changelog;
pub mod icons;
pub mod persistence;
pub mod plugin_manifest;
pub mod plugins;
pub mod settings;
pub mod state;
pub mod theme;
pub mod ui;

pub use backend::{
    audio_analysis, audio_dsp, audio_engine, audio_normalization, database, error, media,
    media_controls, models, services, storage,
};

use iced::{Font, Subscription, Size, window};
use state::{App, Message};

pub const FONT_NAME: &str = "JetBrainsMonoNL Nerd Font";
pub const SANS_FONT_NAME: &str = "Liberation Sans";

const FONT_REGULAR: &[u8] = include_bytes!("assets/fonts/JetBrainsMono-Regular.ttf");
const FONT_MEDIUM: &[u8] = include_bytes!("assets/fonts/JetBrainsMono-Medium.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("assets/fonts/JetBrainsMono-SemiBold.ttf");
const FONT_BOLD: &[u8] = include_bytes!("assets/fonts/JetBrainsMono-Bold.ttf");
const SANS_REGULAR: &[u8] = include_bytes!("assets/fonts/LiberationSans-Regular.ttf");
const SANS_BOLD: &[u8] = include_bytes!("assets/fonts/LiberationSans-Bold.ttf");
const ICON_BYTES: &[u8] = include_bytes!("assets/icons/icon.png");

#[cfg(windows)]
mod windows_startup {
    use std::io::Write;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }

    static DIALOG_SHOWN: AtomicBool = AtomicBool::new(false);

    pub fn log_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| dirs::data_local_dir())
            .unwrap_or_else(std::env::temp_dir);
        base.join("aurora-desktop").join("startup.log")
    }

    pub fn reset_log() {
        let path = log_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::remove_file(&path);
    }

    pub fn log_event(kind: &str, message: &str) {
        let path = log_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let timestamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let _ = writeln!(file, "[{timestamp}] {kind}: {message}");
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn show_error_dialog(title: &str, message: &str) {
        if DIALOG_SHOWN.swap(true, Ordering::SeqCst) {
            return;
        }
        let text = wide(message);
        let caption = wide(title);
        const MB_OK: u32 = 0x0000_0000;
        const MB_ICONERROR: u32 = 0x0000_0010;
        const MB_SETFOREGROUND: u32 = 0x0001_0000;
        const MB_TOPMOST: u32 = 0x0004_0000;
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
            );
        }
    }

    pub fn report_fatal(title: &str, message: &str, show_dialog: bool) {
        let path = log_path();
        log_event("fatal", &format!("{message} (log: {})", path.display()));
        if show_dialog {
            show_error_dialog(
                title,
                &format!("{message}\n\nDetails were written to:\n{}", path.display()),
            );
        }
    }

    pub fn install_panic_hook() {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let payload = if let Some(message) = info.payload().downcast_ref::<&str>() {
                (*message).to_string()
            } else if let Some(message) = info.payload().downcast_ref::<String>() {
                message.clone()
            } else {
                "unknown panic payload".to_string()
            };
            let location = info
                .location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "unknown location".to_string());
            let thread = std::thread::current();
            let thread_name = thread.name().unwrap_or("<unnamed>").to_string();
            let backtrace = std::backtrace::Backtrace::force_capture();
            log_event(
                "panic",
                &format!("panic in thread '{thread_name}' at {location}: {payload}\n{backtrace}"),
            );
            if std::env::var_os("AURORA_NO_PANIC_DIALOG").is_none() {
                show_error_dialog(
                    "AuroraMP",
                    &format!(
                        "AuroraMP encountered a fatal error and must close.\n\n{payload}\n\nDetails were written to:\n{}",
                        log_path().display()
                    ),
                );
            }
            default_hook(info);
        }));
    }
}

/// Records a fatal startup error and alerts the user on Windows, where release
/// builds use the GUI subsystem and have no visible console output.
#[cfg(windows)]
pub fn report_fatal_startup(message: &str) {
    windows_startup::report_fatal("AuroraMP", message, true);
}

pub fn run() -> iced::Result {
    #[cfg(windows)]
    {
        // DXGI vsync presentation can stall for an extra frame interval on
        // Windows software rasterizers, halving animation FPS once rendering
        // is cheap. Prefer AutoNoVsync (Immediate/Mailbox with FIFO fallback)
        // unless the user explicitly selected a presentation mode.
        if std::env::var_os("ICED_PRESENT_MODE").is_none() {
            // SAFETY: called at startup before any worker threads are spawned.
            unsafe {
                std::env::set_var("ICED_PRESENT_MODE", "no_vsync");
            }
        }
    }
    #[cfg(windows)]
    {
        windows_startup::reset_log();
        windows_startup::install_panic_hook();
    }
    let mut builder = env_logger::Builder::new();
    let debug_perf = std::env::var_os("AURORA_DEBUG_PERF").is_some();
    if std::env::var_os("RUST_LOG").is_some() { builder.parse_default_env(); } else if debug_perf {
        builder.parse_filters("aurora_native=info,iced_wgpu=info,wgpu=info,zbus=warn,zbus::object_server=error,tracing=warn,naga=warn,iced=warn,reqwest=warn,sqlx=warn,symphonia=warn,cpal=warn,rodio=warn,souvlaki=warn");
    } else if cfg!(target_os = "android") {
        builder.parse_filters("aurora_native=info,iced_wgpu=info,wgpu=warn,wgpu_hal=warn,naga=warn,iced=warn,reqwest=warn,sqlx=warn,symphonia=warn,cpal=warn,rodio=warn,souvlaki=warn");
    } else {
        builder.parse_filters("aurora_native=info,zbus=warn,zbus::object_server=error,tracing=warn,wgpu=warn,naga=warn,iced=warn,reqwest=warn,sqlx=warn,symphonia=warn,cpal=warn,rodio=warn,souvlaki=warn");
    }
    let _ = builder.try_init();
    if debug_perf { spawn_gpu_probe(); }
    #[cfg(target_os = "android")]
    android_fonts::install_system_fallbacks();

    #[cfg(target_os = "linux")]
    let platform_specific = iced::window::settings::PlatformSpecific {
        application_id: "app.auroramp.desktop".to_string(),
        ..Default::default()
    };
    #[cfg(not(target_os = "linux"))]
    let platform_specific = iced::window::settings::PlatformSpecific::default();
    let mut settings = window::Settings {
        size: Size::new(1280.0, 860.0),
        min_size: Some(Size::new(820.0, 600.0)),
        decorations: cfg!(not(target_os = "android")),
        transparent: false,
        resizable: true,
        platform_specific,
        ..Default::default()
    };
    settings.icon = window::icon::from_file_data(ICON_BYTES, None).ok();

    let result = iced::application(App::boot, update, view)
        .title(App::title)
        .theme(App::theme)
        .subscription(subscription)
        .window(settings)
        .font(FONT_REGULAR)
        .font(FONT_MEDIUM)
        .font(FONT_SEMIBOLD)
        .font(FONT_BOLD)
        .font(SANS_REGULAR)
        .font(SANS_BOLD)
        .default_font(Font::with_name(FONT_NAME))
        // iced only applies multisample antialiasing to triangle/canvas
        // primitives; quads, images and text already antialias analytically.
        // On Windows, full-window canvas stages and lyric sweeps render into an
        // MSAA target that is very expensive on software rasterizers, so keep
        // MSAA disabled there while leaving other platforms unchanged.
        .antialiasing(!cfg!(any(windows, target_os = "android")))
        .run();
    #[cfg(windows)]
    if let Err(error) = &result {
        windows_startup::report_fatal(
            "AuroraMP",
            &format!("AuroraMP failed to start: {error}"),
            true,
        );
    }
    result
}

fn perf_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("AURORA_DEBUG_PERF").is_some())
}

static PERF_LAST_UPDATE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_LAST_VIEW_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_LAST_CANVAS_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn perf_last_frame_at() -> &'static std::sync::Mutex<Option<std::time::Instant>> {
    static AT: std::sync::OnceLock<std::sync::Mutex<Option<std::time::Instant>>> = std::sync::OnceLock::new();
    AT.get_or_init(|| std::sync::Mutex::new(None))
}

/// Records a lyrics canvas draw duration for the next `perf frame` log line.
pub fn perf_record_canvas_draw(micros: u64) {
    if perf_enabled() {
        PERF_LAST_CANVAS_US.fetch_add(micros, std::sync::atomic::Ordering::Relaxed);
    }
}

fn spawn_gpu_probe() {
    std::thread::Builder::new()
        .name("aurora-gpu-probe".to_string())
        .spawn(|| {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
                log::warn!("perf gpu probe runtime unavailable");
                return;
            };
            rt.block_on(async {
                let backends = iced::wgpu::Backends::from_env().unwrap_or(iced::wgpu::Backends::PRIMARY);
                let instance = iced::wgpu::Instance::new(&iced::wgpu::InstanceDescriptor {
                    backends,
                    flags: iced::wgpu::InstanceFlags::empty(),
                    ..Default::default()
                });
                match instance
                    .request_adapter(&iced::wgpu::RequestAdapterOptions {
                        power_preference: iced::wgpu::PowerPreference::HighPerformance,
                        force_fallback_adapter: false,
                        compatible_surface: None,
                    })
                    .await
                {
                    Ok(adapter) => {
                        let info = adapter.get_info();
                        log::info!(
                            "perf gpu adapter backend={:?} name=\"{}\" device_type={:?} vendor=0x{:x} device=0x{:x} configured_present_mode=AutoVsync(FIFO) backends_requested={:?}",
                            info.backend,
                            info.name,
                            info.device_type,
                            info.vendor,
                            info.device,
                            backends
                        );
                    }
                    Err(error) => log::warn!("perf gpu adapter probe failed: {error}"),
                }
            });
        })
        .ok();
}

struct PerfStats {
    view_us: Vec<f32>,
    update_us: Vec<f32>,
    frame_ms: Vec<f32>,
    last_frame: Option<std::time::Instant>,
    frames: u32,
}

static PERF_STATS: std::sync::OnceLock<std::sync::Mutex<PerfStats>> = std::sync::OnceLock::new();

fn perf_stats() -> &'static std::sync::Mutex<PerfStats> {
    PERF_STATS.get_or_init(|| {
        std::sync::Mutex::new(PerfStats {
            view_us: Vec::with_capacity(256),
            update_us: Vec::with_capacity(256),
            frame_ms: Vec::with_capacity(256),
            last_frame: None,
            frames: 0,
        })
    })
}

fn p95(values: &[f32]) -> f32 {
    if values.is_empty() { return 0.0; }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sorted[((sorted.len() - 1) as f32 * 0.95).round() as usize]
}

fn perf_record_update(message: &Message, elapsed_us: f32) {
    let mut stats = perf_stats().lock().unwrap_or_else(|e| e.into_inner());
    stats.update_us.push(elapsed_us);
    if matches!(message, Message::Frame) {
        let now = std::time::Instant::now();
        if let Some(last) = stats.last_frame {
            let ms = now.saturating_duration_since(last).as_secs_f32() * 1000.0;
            if ms.is_finite() && ms > 0.0 { stats.frame_ms.push(ms); }
        }
        stats.last_frame = Some(now);
        stats.frames += 1;
        if stats.frames % 60 == 0 {
            let avg = |v: &[f32]| if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 };
            let frame_avg = avg(&stats.frame_ms);
            log::info!(
                "perf frame_stats frames=60 view_avg={:.3}ms view_p95={:.3}ms update_avg={:.3}ms update_p95={:.3}ms frame_avg={:.2}ms frame_p95={:.2}ms fps={:.1}",
                avg(&stats.view_us) / 1000.0,
                p95(&stats.view_us) / 1000.0,
                avg(&stats.update_us) / 1000.0,
                p95(&stats.update_us) / 1000.0,
                frame_avg,
                p95(&stats.frame_ms),
                if frame_avg > 0.0 { 1000.0 / frame_avg } else { 0.0 }
            );
            stats.view_us.clear();
            stats.update_us.clear();
            stats.frame_ms.clear();
        }
    } else if stats.update_us.len() >= 240 {
        stats.update_us.drain(..120);
    }
}

fn update(app: &mut App, message: Message) -> iced::Task<Message> {
    if perf_enabled() {
        let start = std::time::Instant::now();
        let is_frame = matches!(message, Message::Frame);
        if is_frame {
            let prev_update = PERF_LAST_UPDATE_US.swap(0, std::sync::atomic::Ordering::Relaxed);
            let prev_view = PERF_LAST_VIEW_US.swap(0, std::sync::atomic::Ordering::Relaxed);
            let prev_canvas = PERF_LAST_CANVAS_US.swap(0, std::sync::atomic::Ordering::Relaxed);
            let now = std::time::Instant::now();
            let delta_ms = {
                let mut last = perf_last_frame_at().lock().unwrap_or_else(|e| e.into_inner());
                let delta = last
                    .map(|at| now.saturating_duration_since(at).as_secs_f32() * 1000.0)
                    .unwrap_or(0.0);
                *last = Some(now);
                delta
            };
            log::info!(
                "perf frame update_us={prev_update} view_us={prev_view} canvas_us={prev_canvas} delta_ms={delta_ms:.2}"
            );
        }
        let task = app.update(message);
        app.sync_derived_mobile_anims();
        let us = start.elapsed().as_secs_f32() * 1_000_000.0;
        if is_frame {
            PERF_LAST_UPDATE_US.store(us as u64, std::sync::atomic::Ordering::Relaxed);
        } else if us >= 2000.0 {
            log::info!("perf update_slow {:.2}ms", us / 1000.0);
        }
        if is_frame || us >= 2000.0 { perf_record_update(&Message::Frame, us); }
        task
    } else {
        let task = app.update(message);
        app.sync_derived_mobile_anims();
        task
    }
}

fn view(app: &App) -> iced::Element<'_, Message> {
    if perf_enabled() {
        let start = std::time::Instant::now();
        let element = ui::view(app);
        let us = start.elapsed().as_secs_f32() * 1_000_000.0;
        PERF_LAST_VIEW_US.store(us as u64, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut stats) = perf_stats().lock() {
            stats.view_us.push(us);
            if stats.view_us.len() > 240 { stats.view_us.drain(..120); }
        }
        element
    } else { ui::view(app) }
}

fn subscription(app: &App) -> Subscription<Message> {
    let tick = if app.playback.is_playing { std::time::Duration::from_millis(100) }
        else if app.full_mode_open || app.lyrics.open { std::time::Duration::from_millis(250) }
        else { std::time::Duration::from_secs(1) };
    let event_sub = iced::event::listen_with(|event, status, _window| match event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. })
            if status == iced::event::Status::Ignored =>
        {
            #[cfg(not(target_os = "android"))]
            {
                Some(Message::Key(key, modifiers))
            }
            #[cfg(target_os = "android")]
            {
                // Mobile shell has no desktop keyboard shortcuts; text input
                // widgets still receive events through iced's event pipeline.
                let _ = (key, modifiers);
                None
            }
        }
        iced::Event::Touch(
            iced::touch::Event::FingerPressed { .. } | iced::touch::Event::FingerMoved { .. },
        ) => Some(Message::MobilePointerActivity { active: true }),
        iced::Event::Touch(
            iced::touch::Event::FingerLifted { .. } | iced::touch::Event::FingerLost { .. },
        ) => Some(Message::MobilePointerActivity { active: false }),
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Some(Message::CursorMoved(position)),
        iced::Event::Window(iced::window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
        iced::Event::Window(iced::window::Event::Focused) => Some(Message::WindowFocused(true)),
        iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::WindowFocused(false)),
        _ => None,
    });
    let mut subscriptions = vec![
        iced::time::every(tick).map(|_| Message::Tick),
        event_sub,
        iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size)),
    ];
    let playing_animation = app.playback.is_playing
        && (app.full_mode_open || app.lyrics.open || (app.settings.visualization_enabled && app.full_mode_open));
    let remote_playing = app.remote_client.connected
        && app
            .remote_client
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.playing)
            .unwrap_or(false);
    let mobile_animation = cfg!(target_os = "android")
        && app.mobile_active
        && (app.playback.is_playing
            || remote_playing
            || app.mobile_lyrics_scroll_anim.is_some()
            || app.remote_upload.is_some()
            || app.device_audio_scanning
            || app.deps_busy
            || app.search_loading
            || app.download_busy
            || app.downloading_id.is_some());
    let toast_animation = app.settings.animations_enabled && !app.toasts.is_empty();
    if playing_animation || app.animations_active() || mobile_animation || toast_animation {
        subscriptions.push(iced::window::frames().map(|_| Message::Frame));
    }
    Subscription::batch(subscriptions)
}
