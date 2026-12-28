use iced::widget::{button, column, container, row, space, stack};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow,
};

use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{btn_style, ButtonKind, c, txt, ui_regular, ui_weight};
use crate::ui::lyrics_view;

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let backdrop = button(space())
        .width(Fill)
        .height(Fill)
        .on_press(Message::CloseLyrics)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(c(if glass {
                g.scrim
            } else {
                crate::theme::Rgba::rgba(0, 0, 0, 0.7)
            }))),
            text_color: Color::TRANSPARENT,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });

    let title = app
        .current
        .as_ref()
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "No track".to_string());
    let author = app
        .current
        .as_ref()
        .map(|track| track.author.clone())
        .unwrap_or_default();

    let eyebrow = txt(
        "Lyrics Viewer",
        t.s(0.625),
        if glass { g.text_muted } else { t.text_muted },
        ui_regular(mode),
    );
    let heading = container(txt(
        title,
        if glass { t.sm() } else { t.sm() },
        if glass { g.text_bright } else { t.text_bright },
        ui_weight(mode, iced::font::Weight::Semibold),
    ))
    .width(Fill)
    .clip(true);
    let sub = container(txt(
        author,
        t.s(0.6875),
        if glass { g.text_muted } else { t.text_muted },
        ui_regular(mode),
    ))
    .width(Fill)
    .clip(true);

    let close = button(txt(
        if glass { "Close" } else { "[ Close ]" },
        if glass { t.s(0.6875) } else { t.xs() },
        if glass { g.text_muted } else { t.text_muted },
        ui_regular(mode),
    ))
    .padding(iced::Padding {
        top: if glass { t.s(0.375) } else { t.s(0.25) },
        right: if glass { t.s(0.75) } else { t.s(0.625) },
        bottom: if glass { t.s(0.375) } else { t.s(0.25) },
        left: if glass { t.s(0.75) } else { t.s(0.625) },
    })
    .on_press(Message::CloseLyrics)
    .style(move |_, status| {
        if glass {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                text_color: c(if hovered { g.text } else { g.text_muted }),
                border: Border {
                    color: c(if hovered { g.accent } else { g.border }),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        } else {
            btn_style(t, mode, ButtonKind::Subtle, status)
        }
    });

    let header = container(
        row![
            column![eyebrow, heading, sub].spacing(2).width(Fill),
            close,
        ]
        .spacing(t.s(0.75))
        .align_y(Alignment::Start)
        .width(Fill),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 0.0,
        bottom: t.s(0.625),
        left: 0.0,
    })
    .width(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(if glass { g.text } else { t.text })),
        border: Border {
            color: c(if glass { g.border } else { t.border }),
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let margin = t.s(0.75);
    let drawer = container(
        column![header, container(lyrics_view::view(app)).height(Fill).width(Fill)]
            .spacing(t.s(0.5))
            .height(Fill)
            .width(Fill),
    )
    .width(Length::Fixed(520.0))
    .height(Fill)
    .padding(if glass { t.s(0.75) } else { t.s(0.75) })
    .style(move |_| {
        if glass {
            container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Color(c(g.surface_strong))),
                border: Border {
                    color: c(g.border),
                    width: 1.0,
                    radius: 24.0.into(),
                },
                shadow: Shadow {
                    color: c(g.shadow),
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 24.0,
                },
                snap: true,
            }
        } else {
            container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.panel))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    });

    let drawer_layer: Element<'_, Message> = container(
        row![space().width(Fill), drawer]
            .height(Fill)
            .width(Fill)
            .padding(if glass { margin } else { 0.0 }),
    )
    .height(Fill)
    .width(Fill)
    .into();

    stack(vec![backdrop.into(), drawer_layer]).into()
}
