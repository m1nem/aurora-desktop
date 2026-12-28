use iced::widget::{column, container, space};
use iced::{Element, Fill};

use crate::state::{App, Message};
use crate::ui::common::{panel_style, regular, txt, weight};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let header = container(
        column![
            txt("Developer Docs", t.lg(), t.text_bright, weight(iced::font::Weight::Bold)),
            space().height(6),
            txt(
                "Documentation for CSS variables, visual hooks, plugin manifests, and the Host API.",
                t.xs(),
                t.text_muted,
                regular()
            ),
            space().height(12),
            txt(
                "Not yet ported in native build — plugin sandbox documentation arrives with the plugin runtime phase.",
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
