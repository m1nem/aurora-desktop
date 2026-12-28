pub mod backend;
pub mod icons;
pub mod state;
pub mod theme;
pub mod view;

pub use backend::{
    audio_analysis, audio_dsp, audio_engine, audio_normalization, database, error, media,
    media_controls, models, services, storage,
};

use iced::{Font, Subscription, Size, window};
use state::{App, Message};

pub const FONT_NAME: &str = "JetBrainsMonoNL Nerd Font";

const FONT_BYTES: &[u8] = include_bytes!("assets/fonts/JetBrainsMono-Regular.ttf");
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

    iced::application(App::boot, App::update, view::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(subscription)
        .window(settings)
        .font(FONT_BYTES)
        .default_font(Font::with_name(FONT_NAME))
        .antialiasing(true)
        .run()
}

fn subscription(app: &App) -> Subscription<Message> {
    if app.current.is_some() {
        iced::time::every(state::tick_duration()).map(|_| Message::Tick)
    } else {
        iced::time::every(state::tick_duration()).map(|_| Message::Tick)
    }
}
