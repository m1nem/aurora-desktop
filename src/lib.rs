pub mod backend;
pub mod changelog;
pub mod icons;
pub mod persistence;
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

pub fn run() -> iced::Result {
    let mut builder = env_logger::Builder::new();
    if std::env::var_os("RUST_LOG").is_some() { builder.parse_default_env(); } else {
        builder.parse_filters("aurora_native=info,zbus=warn,zbus::object_server=error,tracing=warn,wgpu=warn,naga=warn,iced=warn,reqwest=warn,sqlx=warn,symphonia=warn,cpal=warn,rodio=warn,souvlaki=warn");
    }
    let _ = builder.try_init();

    let mut settings = window::Settings {
        size: Size::new(1280.0, 860.0),
        min_size: Some(Size::new(820.0, 600.0)),
        decorations: false,
        transparent: false,
        resizable: true,
        platform_specific: iced::window::settings::PlatformSpecific { application_id: "app.auroramp.desktop".to_string(), ..Default::default() },
        ..Default::default()
    };
    settings.icon = window::icon::from_file_data(ICON_BYTES, None).ok();

    iced::application(App::boot, update, ui::view)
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
        .antialiasing(true)
        .run()
}

fn update(app: &mut App, message: Message) -> iced::Task<Message> {
    if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
        let start = std::time::Instant::now();
        let task = app.update(message);
        if start.elapsed().as_millis() >= 8 { log::info!("perf update {}us", start.elapsed().as_micros()); }
        task
    } else { app.update(message) }
}

fn subscription(app: &App) -> Subscription<Message> {
    let tick = if app.playback.is_playing { std::time::Duration::from_millis(100) }
        else if app.full_mode_open || app.lyrics.open { std::time::Duration::from_millis(250) }
        else { std::time::Duration::from_secs(1) };
    let event_sub = iced::event::listen_with(|event, _status, _window| match event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => Some(Message::Key(key, modifiers)),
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
    if app.playback.is_playing && (app.full_mode_open || app.lyrics.open || app.settings.visualization_enabled && app.full_mode_open) { subscriptions.push(iced::window::frames().map(|_| Message::Frame)); }
    Subscription::batch(subscriptions)
}
