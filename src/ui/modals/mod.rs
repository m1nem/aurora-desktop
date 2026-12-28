use iced::{Element, Fill};
use iced::widget::{container, stack};
use crate::state::{App, Message};

pub fn overlay<'a>(app: &'a App, base: Element<'a, Message>) -> Element<'a, Message> {
    let mut layers: Vec<Element<'a, Message>> = vec![base];
    if let Some(queue) = crate::ui::download_queue::overlay(app) {
        layers.push(queue);
    }
    if app.lyrics.open && !app.full_mode_open {
        layers.push(lyrics::view(app));
    }
    if app.full_mode_open {
        layers.push(crate::ui::full_mode::view(app));
    }
    if app.installer.open {
        layers.push(installer::view(app));
    }
    if let Some(onboarding) = &app.onboarding {
        layers.push(onboarding::view(app, onboarding));
    }
    if app.changelog.open {
        layers.push(changelog::view(app));
    }
    if app.equalizer_open {
        layers.push(equalizer::view(app));
    }
    if app.import_kind.is_some() {
        layers.push(import_prompt::view(app));
    }
    if let Some(q) = crate::ui::queue_drawer::overlay(app) { layers.push(q); }
    if app.shortcuts_open { layers.push(shortcuts::view(app)); }
    if app.playlist_picker_track.is_some() { layers.push(playlist_picker::view(app)); }
    if let Some(menu) = crate::ui::context_menu::overlay(app) { layers.push(menu); }
    if let Some(toasts) = crate::ui::toast::overlay(app) { layers.push(toasts); }
    if layers.len() == 1 {
        layers.pop().unwrap_or_else(|| container(iced::widget::space()).width(Fill).height(Fill).into())
    } else {
        stack(layers).into()
    }
}

pub mod changelog;
pub mod equalizer;
pub mod import_prompt;
pub mod installer;
pub mod lyrics;
pub mod playlist_picker;
pub mod shortcuts;
pub mod onboarding;

#[allow(dead_code)]
fn _full<'a>(child: Element<'a, Message>) -> Element<'a, Message> {
    container(child).width(Fill).height(Fill).into()
}
