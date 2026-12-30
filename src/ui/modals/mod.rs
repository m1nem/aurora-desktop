use iced::{Element, Fill};
use iced::widget::{container, stack};
use crate::state::{App, Message};

fn slide_in<'a>(app: &'a App, key: &str, element: Element<'a, Message>) -> Element<'a, Message> {
    let progress = if !app.settings.animations_enabled {
        1.0
    } else if app.anim_targets.contains_key(key) || app.anim_values.contains_key(key) {
        crate::state::ease_out_cubic(app.anim_value(key).clamp(0.0, 1.0))
    } else {
        1.0
    };
    // Keep the wrapper in the widget tree even when settled so overlay
    // insertion/removal never changes the base view's tree path.
    container(element)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: (1.0 - progress) * 12.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into()
}

pub fn overlay<'a>(app: &'a App, base: Element<'a, Message>) -> Element<'a, Message> {
    let mut layers: Vec<Element<'a, Message>> = vec![base];
    if let Some(queue) = crate::ui::download_queue::overlay(app) {
        layers.push(queue);
    }
    if (app.lyrics.open && !app.full_mode_open)
        || (app.settings.animations_enabled && app.anim_value("desktop:lyrics") > 0.004)
    {
        layers.push(slide_in(app, "desktop:lyrics", lyrics::view(app)));
    }
    if app.full_mode_open
        || (app.settings.animations_enabled && app.anim_value("desktop:full") > 0.004)
    {
        layers.push(slide_in(app, "desktop:full", crate::ui::full_mode::view(app)));
    }
    if app.installer.open {
        layers.push(slide_in(app, "desktop:installer", installer::view(app)));
    }
    if let Some(onboarding) = &app.onboarding {
        layers.push(onboarding::view(app, onboarding));
    }
    if app.changelog.open {
        layers.push(changelog::view(app));
    }
    if app.equalizer_open {
        layers.push(slide_in(app, "desktop:equalizer", equalizer::view(app)));
    }
    if app.import_kind.is_some() {
        layers.push(slide_in(app, "desktop:import", import_prompt::view(app)));
    }
    if let Some(q) = crate::ui::queue_drawer::overlay(app) { layers.push(q); }
    if app.shortcuts_open { layers.push(slide_in(app, "desktop:shortcuts", shortcuts::view(app))); }
    if app.playlist_picker_track.is_some() { layers.push(slide_in(app, "desktop:picker", playlist_picker::view(app))); }
    if let Some(menu) = crate::ui::context_menu::overlay(app) { layers.push(menu); }
    if let Some(toasts) = crate::ui::toast::overlay(app) { layers.push(toasts); }
    // Always keep the root as a Stack so toggling overlays/toasts never
    // remounts the base view (and its scrollable state).
    stack(layers).width(Fill).height(Fill).into()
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
