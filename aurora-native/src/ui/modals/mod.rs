use iced::{Element, Fill};
use iced::widget::{container, stack};
use crate::state::{App, Message};

pub fn overlay<'a>(app: &'a App, base: Element<'a, Message>) -> Element<'a, Message> {
    if let Some(onboarding) = &app.onboarding {
        return stack(vec![base, onboarding::view(app, onboarding)]).into();
    }
    if app.changelog.open {
        return stack(vec![base, changelog::view(app)]).into();
    }
    if app.equalizer_open {
        return stack(vec![base, equalizer::view(app)]).into();
    }
    if app.import_kind.is_some() {
        return stack(vec![base, import_prompt::view(app)]).into();
    }
    base
}

pub mod changelog;
pub mod equalizer;
pub mod import_prompt;
pub mod onboarding;

#[allow(dead_code)]
fn _full<'a>(child: Element<'a, Message>) -> Element<'a, Message> {
    container(child).width(Fill).height(Fill).into()
}
