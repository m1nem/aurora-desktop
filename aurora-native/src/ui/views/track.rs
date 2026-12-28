use iced::widget::{column, container, space};
use iced::{Element, Fill};

use crate::state::App;
use crate::ui::common::{panel_style, regular, txt, weight};

pub fn view<'a>(app: &'a App, id: &str) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let title = app
        .tracks
        .iter()
        .find(|track| track.id == id)
        .map(|track| track.title.clone())
        .unwrap_or_else(|| format!("Track: {id}"));
    let header = container(
        column![
            txt("TRACK DETAILS", 10.0, t.text_muted, regular()),
            txt(title, t.base(), t.text_bright, weight(iced::font::Weight::Bold)),
            space().height(8),
            txt(
                "Not yet ported in native build — audio quality inspector and share links arrive in a later phase.",
                t.xs(),
                t.text_muted,
                regular()
            ),
        ]
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));
    column![header].width(Fill).into()
}

use crate::state::Message;
