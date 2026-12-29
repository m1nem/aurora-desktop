use iced::widget::{button, column, container, image, row, space, text_input};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Length, Shadow,
};

use crate::icons;
use crate::state::{App, ContextSource, Message};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, regular, ui_regular, ui_weight, weight,
};

pub fn track_art<'a>(app: &App, track_id: &str, size: f32, glass: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let radius = if glass { 9.0_f32 } else { 8.0_f32 };
    let inner: Element<'a, Message> = if let Some(handle) = app.thumbnails.get(track_id) {
        image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        let (bg, fg) = if glass {
            (t.glass.input, t.glass.accent)
        } else {
            (t.input, t.text_muted)
        };
        container(icon(icons::MUSIC, size * 0.5, c(fg)))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(bg))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius.into(),
                },
                ..Default::default()
            })
            .into()
    };
    if glass {
        container(inner)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.glass.input))),
                border: Border {
                    color: c(t.glass.border_strong),
                    width: 1.0,
                    radius: 9.0.into(),
                },
                shadow: Shadow {
                    color: c(t.glass.highlight),
                    offset: iced::Vector::new(0.0, 1.0),
                    blur_radius: 0.0,
                },
                ..Default::default()
            })
            .into()
    } else {
        container(inner)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.input))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            })
            .into()
    }
}

pub fn add_to_playlist_button<'a>(
    app: &App,
    track_id: &str,
    compact: bool,
    glass: bool,
) -> Element<'a, Message> {
    let t = app.tokens;
    let active = app.add_menu_track.as_deref() == Some(track_id);
    if compact {
        button(icon(icons::PLUS, 14.0, c(if active { t.glass.accent } else { t.glass.text })))
            .width(28)
            .height(28)
            .padding(7)
            .on_press(Message::AddMenuToggle(track_id.to_string()))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if hovered || active {
                        t.glass.accent_soft
                    } else {
                        t.glass.row
                    }))),
                    text_color: c(if hovered || active {
                        t.glass.accent
                    } else {
                        t.glass.text
                    }),
                    border: Border {
                        color: c(if hovered || active {
                            t.glass.accent
                        } else {
                            t.glass.border
                        }),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .into()
    } else {
        button(
            iced::widget::text("[ +PL ]")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if active { t.text_bright } else { t.text_muted })),
        )
        .padding(iced::Padding {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        })
        .on_press(Message::AddMenuToggle(track_id.to_string()))
        .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status))
        .into()
    }
}

pub fn add_to_playlist_panel<'a>(app: &'a App, track_id: &str) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let mut list: iced::widget::Column<'_, Message> = column(Vec::new()).spacing(2).width(Fill);
    if app.playlists.is_empty() {
        list = list.push(
            iced::widget::text("No playlists yet.")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass {
                    t.glass.text_muted
                } else {
                    t.text_muted
                }))
        );
    }
    for playlist in &app.playlists {
        let count = playlist
            .track_ids
            .iter()
            .filter(|id| *id == track_id)
            .count();
        let suffix = if count > 0 {
            format!("[In playlist ×{count}]")
        } else {
            "[+]".to_string()
        };
        let text_color = if glass { t.glass.text } else { t.text };
        let item: Element<'_, Message> = button(
            row![
                iced::widget::text(playlist.name.clone())
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(text_color))
                    .wrapping(iced::widget::text::Wrapping::None),
                space().width(Fill),
                iced::widget::text(suffix)
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { t.glass.accent } else { t.border_bright })),
            ]
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding(iced::Padding {
            top: 2.0,
            right: 6.0,
            bottom: 2.0,
            left: 6.0,
        })
        .on_press(Message::AddTrackToPlaylist {
            playlist_id: playlist.id.clone(),
            track_id: track_id.to_string(),
        })
        .style(move |_: &iced::Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(Background::Color(c(if glass {
                        t.glass.row_hover
                    } else {
                        t.hover
                    })))
                } else {
                    None
                },
                text_color: c(text_color),
                border: Border {
                    color: if hovered {
                        c(if glass { t.glass.border } else { t.border })
                    } else {
                        Color::TRANSPARENT
                    },
                    width: 1.0,
                    radius: if glass { 8.0.into() } else { 0.0.into() },
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into();
        list = list.push(item);
    }
    let input = text_input("New playlist name...", &app.add_menu_new_name).id("aurora-add-menu-new")
        .on_input(Message::AddMenuNewNameChanged)
        .on_submit(Message::CreatePlaylistAndAdd(track_id.to_string()))
        .padding(iced::Padding {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        })
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .style(input_style(t, app.settings.ui_mode, glass, !glass));
    let add_btn = button(
        iced::widget::text("[+]")
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text } else { t.text_bright })),
    )
    .padding(iced::Padding {
        top: 4.0,
        right: 8.0,
        bottom: 4.0,
        left: 8.0,
    })
    .on_press(Message::CreatePlaylistAndAdd(track_id.to_string()))
    .style(move |_, status| btn_style(t, app.settings.ui_mode, ButtonKind::Pill, status));

    let panel_col = column![
        iced::widget::text("Add to Playlist")
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text } else { t.text_bright })),
        container(list).max_height(180).clip(true),
        row![input.width(Fill), add_btn]
            .spacing(4)
            .align_y(Alignment::Center)
            .width(Fill),
    ]
    .spacing(6)
    .width(Length::Fixed(t.s(16.0)));
    let panel = container(panel_col)
    .padding(10)
    .width(Length::Fixed(t.s(16.0)))
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass {
            t.glass.surface_solid
        } else {
            t.panel
        }))),
        border: Border {
            color: c(if glass {
                t.glass.border_strong
            } else {
                t.border_bright
            }),
            width: 1.0,
            radius: if glass { 16.0.into() } else { 0.0.into() },
        },
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.35),
            offset: iced::Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        ..Default::default()
    });

    container(panel)
        .width(Fill)
        .align_x(Alignment::End)
        .padding(iced::Padding {
            top: 4.0,
            right: 0.0,
            bottom: 4.0,
            left: 0.0,
        })
        .into()
}

pub fn with_context_menu<'a>(element: Element<'a, Message>, track_id: &str, source: ContextSource, playlist_id: Option<String>) -> Element<'a, Message> {
    iced::widget::mouse_area(element).on_right_press(Message::OpenContextMenu { track_id: track_id.to_string(), source, playlist_id }).into()
}
