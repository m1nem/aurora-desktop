use iced::widget::{button, column, container, row, space};
use iced::{Alignment, Background, Border, Element, Fill};

use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{ButtonKind, btn_style, c, icon, panel_style, regular, txt, weight};
use crate::icons;

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let header = container(
        column![
            txt("Search", t.base(), t.text_bright, weight(iced::font::Weight::Bold)),
            space().height(6),
            txt(
                "YouTube Music search is always available. External search and MP3 download are an optional integration powered by yt-dlp and disabled by default.",
                t.xs(),
                t.text_muted,
                regular()
            ),
            space().height(12),
            txt(
                "Not yet ported in native build — search, downloader, and installer arrive in Phase 5.",
                t.xs(),
                t.accent,
                regular()
            ),
        ]
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));

    column![header].spacing(t.s(1.0)).width(Fill).into()
}
