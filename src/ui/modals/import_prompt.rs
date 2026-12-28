use iced::widget::{button, column, container, row, space, text_input};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector};

use crate::state::{App, ImportKind, Message};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, input_style, regular, ui_regular, ui_weight, weight,
};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let kind = app.import_kind.unwrap_or(ImportKind::Files);
    let (title, description, placeholder) = match kind {
        ImportKind::Csv => (
            "Import Playlist (CSV)",
            "Enter the path to an Exportify CSV file. Rows are matched against your local library in CSV order; unmatched rows need the YouTube downloader, which is not yet ported in the native build.",
            "/path/to/exportify-playlist.csv",
        ),
        ImportKind::Files => (
            "Import MP3",
            "Enter the path to an audio file (or folder) to import into your library.",
            "/path/to/song.mp3",
        ),
        ImportKind::Folder => (
            "Import Folder",
            "Enter the path to a folder of audio files. Folder selection imports the files once; Aurora does not watch the original folder for future changes.",
            "/path/to/music",
        ),
    };

    let input = text_input(placeholder, &app.import_path_value).id("aurora-import-path")
        .on_input(Message::ImportPathChanged)
        .on_submit(Message::ImportConfirm)
        .padding(iced::Padding {
            top: 10.0,
            right: 14.0,
            bottom: 10.0,
            left: 14.0,
        })
        .size(if glass { t.xs() } else { t.xs() })
        .font(ui_regular(app.settings.ui_mode))
        .width(Fill)
        .style(input_style(t, mode, glass, !glass));

    let cancel = button(
        iced::widget::text(if glass { "Cancel" } else { "[ Cancel ]" })
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text } else { t.text_muted })),
    )
    .padding(iced::Padding { top: 6.0, right: 14.0, bottom: 6.0, left: 14.0 })
    .on_press(Message::ImportCancel)
    .style(move |_, status| {
        if glass {
            btn_style(t, mode, ButtonKind::Pill, status)
        } else {
            btn_style(t, mode, ButtonKind::Subtle, status)
        }
    });

    let confirm = button(
        iced::widget::text(if glass { "Import" } else { "[ Import ]" })
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.accent_contrast } else { t.text_bright })),
    )
    .padding(iced::Padding { top: 6.0, right: 14.0, bottom: 6.0, left: 14.0 })
    .on_press(Message::ImportConfirm)
    .style(move |_, status| {
        if glass {
            btn_style(t, mode, ButtonKind::PillPrimary, status)
        } else {
            btn_style(t, mode, ButtonKind::PillPrimary, status)
        }
    });

    let panel_col = column![
        iced::widget::text(title)
            .size(t.base())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright })),
        iced::widget::text(description)
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        input,
        row![space().width(Fill), cancel, confirm]
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .width(Fill),
    ]
    .spacing(t.s(0.75))
    .width(Length::Fixed(560.0));
    let panel = container(panel_col)
        .padding(t.s(1.25))
        .width(Length::Fixed(560.0))
        .style(move |_| {
        if glass {
            container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Color(c(g.modal))),
                border: Border {
                    color: c(g.modal_border),
                    width: 1.0,
                    radius: 20.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba8(0, 0, 0, 0.4),
                    offset: Vector::new(0.0, 18.0),
                    blur_radius: 44.0,
                },
                snap: true,
            }
        } else {
            container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.panel))),
                border: Border {
                    color: c(t.border_bright),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    });

    container(panel)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .padding(24)
        .style(move |_| container::Style {
            background: Some(Background::Color(if glass {
                c(g.scrim)
            } else {
                Color::from_rgba8(0, 0, 0, 0.75)
            })),
            ..Default::default()
        })
        .into()
}
