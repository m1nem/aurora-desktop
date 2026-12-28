use iced::widget::{container, space};
use iced::{Element, Fill};
use crate::state::{App, Message};
pub fn view(_app: &App) -> Element<'_, Message> {
    container(space()).width(Fill).height(Fill).into()
}
