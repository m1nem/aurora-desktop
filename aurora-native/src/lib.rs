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
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();

    let mut settings = window::Settings {
        size: Size::new(1280.0, 860.0),
        min_size: Some(Size::new(820.0, 600.0)),
        decorations: false,
        transparent: false,
        resizable: true,
        ..Default::default()
    };
    settings.icon = window::icon::from_file_data(ICON_BYTES, None).ok();

    iced::application(App::boot, App::update, ui::view)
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

fn subscription(app: &App) -> Subscription<Message> {
    let mut subscriptions = vec![
        iced::time::every(state::tick_duration()).map(|_| Message::Tick),
        iced::keyboard::listen().filter_map(|event| match event {
            iced::keyboard::Event::KeyPressed { key, .. } => Some(Message::Key(key)),
            _ => None,
        }),
        iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size)),
    ];
    if app.full_mode_open || app.lyrics.open {
        subscriptions.push(iced::window::frames().map(|_| Message::Frame));
    }
    Subscription::batch(subscriptions)
}
