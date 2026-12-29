use iced::widget::{button, column, container, row, scrollable, space, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, ContextSource, ImportKind, Message, format_duration};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, panel_style, regular, scroll_style, ui_regular, ui_weight, weight,
};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let import_btn = button(
        iced::widget::text(if glass {
            "Import Playlist (CSV)"
        } else {
            "[ Import Playlist (CSV) ]"
        })
        .size(if glass { t.xs() } else { t.xs() })
        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
        .color(c(if glass { g.accent_contrast } else { t.text_bright })),
    )
    .padding(iced::Padding {
        top: if glass { t.s(0.5) } else { t.s(0.375) },
        right: if glass { t.s(1.0) } else { t.s(0.75) },
        bottom: if glass { t.s(0.5) } else { t.s(0.375) },
        left: if glass { t.s(1.0) } else { t.s(0.75) },
    })
    .on_press(Message::ImportRequested(ImportKind::Csv))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if glass {
            button::Style {
                background: Some(Background::Color(c(g.accent))),
                text_color: c(g.accent_contrast),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow {
                    color: c(g.accent_glow),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 28.0,
                },
                snap: true,
            }
        } else {
            button::Style {
                background: Some(Background::Color(c(if hovered {
                    t.invert_bg
                } else {
                    t.input
                }))),
                text_color: c(if hovered { t.invert_text } else { t.text_bright }),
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

    let import_hint: Element<'_, Message> = if app.settings.plugins.yt_dlp {
        space().width(0).into()
    } else {
        iced::widget::text("Enable YouTube Downloader in Marketplace to import.")
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text_muted } else { t.text_dim }))
            .into()
    };

    let header = container(
        row![
            column![
                iced::widget::text("Playlists")
                    .size(t.base())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text } else { t.text_bright })),
                iced::widget::text(
                    "Group indexed local and streaming audio tracks into custom sequential playlists, or import a Spotify playlist exported with Exportify."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(4)
            .width(Fill),
            column![import_btn, import_hint]
                .spacing(4)
                .align_x(Alignment::End),
        ]
        .spacing(t.s(0.75))
        .align_y(Alignment::Start)
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));

    let mut root = column![header].spacing(t.s(1.0)).width(Fill);

    if let Some(status) = &app.playlist_notice {
        let notice = container(
            row![
                iced::widget::text(status.clone())
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .width(Fill),
                button(
                    iced::widget::text(if glass { "Cancel" } else { "[ Cancel ]" })
                        .size(10.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                )
                .padding(iced::Padding { top: 2.0, right: 8.0, bottom: 2.0, left: 8.0 })
                .on_press(Message::DismissPlaylistNotice)
                .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(t.s(0.625))
        .width(Fill)
        .style(move |_| {
            let mut s = panel_style(t, mode, false);
            s.border.radius = if glass { 12.0.into() } else { 0.0.into() };
            s
        });
        root = root.push(notice);
    }

    let body: Element<'_, Message> = match &app.selected_playlist {
        None => no_selection(app),
        Some(playlist_id) => {
            if let Some(playlist) = app.playlists.iter().find(|p| &p.id == playlist_id) {
                selected_playlist_view(app, playlist)
            } else {
                no_selection(app)
            }
        }
    };
    root = root.push(body);
    root.into()
}

fn no_selection(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let new_input = text_input("New playlist name...", &app.playlist_new_name).id("aurora-playlist-new")
        .on_input(Message::PlaylistNewNameChanged)
        .on_submit(Message::CreatePlaylist)
        .padding(iced::Padding {
            top: t.s(0.5),
            right: t.s(1.0),
            bottom: t.s(0.5),
            left: t.s(1.0),
        })
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .width(Fill)
        .style(input_style(t, mode, glass, !glass));

    let create = button(
        iced::widget::text(if glass { "Create Playlist" } else { "[ + Create Playlist ]" })
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.accent_contrast } else { t.text_bright })),
    )
    .padding(iced::Padding {
        top: t.s(0.5),
        right: t.s(1.0),
        bottom: t.s(0.5),
        left: t.s(1.0),
    })
    .on_press_maybe(if app.playlist_new_name.trim().is_empty() {
        None
    } else {
        Some(Message::CreatePlaylist)
    })
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if glass {
            button::Style {
                background: Some(Background::Color(c(g.accent))),
                text_color: c(g.accent_contrast),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        } else {
            button::Style {
                background: Some(Background::Color(c(if hovered { t.invert_bg } else { t.panel }))),
                text_color: c(if hovered { t.invert_text } else { t.text_bright }),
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

    let export = button(
        iced::widget::text(if glass { "Export CSV" } else { "[ Export CSV ]" })
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text } else { t.text_muted })),
    )
    .padding(iced::Padding {
        top: t.s(0.5),
        right: t.s(1.0),
        bottom: t.s(0.5),
        left: t.s(1.0),
    })
    .on_press_maybe(if app.playlists.is_empty() {
        None
    } else {
        Some(Message::ExportCsv)
    })
    .style(move |_, status| {
        if glass {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                text_color: c(g.text),
                border: Border {
                    color: c(if hovered { g.accent } else { g.border_strong }),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        } else {
            btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status)
        }
    });

    let mut create_children: Vec<Element<'_, Message>> = Vec::new();
    if !glass {
        create_children.push(
            iced::widget::text(">")
                .size(t.xs())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Bold))
                .color(c(t.border_bright))
                .into(),
        );
    }
    create_children.push(new_input.into());
    create_children.push(create.into());
    create_children.push(export.into());
    let create_row = container(
        row(create_children)
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .padding(t.s(0.75))
            .width(Fill),
    )
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));

    let mut children: Vec<Element<'_, Message>> = vec![create_row.into()];
    if app.playlists.is_empty() {
        let empty = container(
            column![
                iced::widget::text("No playlists yet.")
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text } else { t.text_bright })),
                iced::widget::text("Create a playlist above to organize your music collections.")
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .padding(t.s(1.5))
        .width(Fill)
        .center_x(Fill)
        .style(move |_| panel_style(t, mode, false));
        children.push(empty.into());
    } else {
        let mut cards_rows: Vec<Element<'_, Message>> = Vec::new();
        for chunk in app.playlists.chunks(3) {
            let mut card_cells: Vec<Element<'_, Message>> = Vec::new();
            for playlist in chunk {
                card_cells.push(playlist_card(app, playlist));
            }
            while card_cells.len() < 3 {
                card_cells.push(space().width(Fill).into());
            }
            cards_rows.push(
                row(card_cells)
                    .spacing(t.s(0.75))
                    .width(Fill)
                    .into(),
            );
        }
        children.push(column(cards_rows).spacing(t.s(0.75)).width(Fill).into());
    }
    column(children).spacing(t.s(1.0)).width(Fill).into()
}

fn playlist_card<'a>(app: &'a App, playlist: &'a crate::backend::models::library::Playlist) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let idx = app
        .playlists
        .iter()
        .position(|p| p.id == playlist.id)
        .unwrap_or(0);
    let is_queue = app.queue_playlist_id.as_deref() == Some(playlist.id.as_str());
    let count = playlist.track_ids.len();

    let count_widget: Element<'a, Message> = if glass {
        container(
            iced::widget::text(format!(
                "{count} {}",
                if count == 1 { "track" } else { "tracks" }
            ))
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(g.text)),
        )
        .padding(iced::Padding { top: 2.0, right: 8.0, bottom: 2.0, left: 8.0 })
        .style(move |_: &iced::Theme| container::Style {
            background: Some(Background::Color(c(g.row))),
            border: Border { color: c(g.border), width: 1.0, radius: 999.0.into() },
            ..Default::default()
        })
        .into()
    } else {
        iced::widget::text(if is_queue {
            format!("{count} {} · ACTIVE", if count == 1 { "track" } else { "tracks" })
        } else {
            format!("{count} {}", if count == 1 { "track" } else { "tracks" })
        })
        .size(11.0)
        .font(ui_regular(app.settings.ui_mode))
        .color(c(t.text_dim))
        .into()
    };
    let top = row![
        column![
            row![
                iced::widget::text(if glass {
                    format!("Playlist {}", idx + 1)
                } else {
                    format!("Playlist {:02}", idx + 1)
                })
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_dim } else { t.text_dim })),
                space().width(Fill),
                count_widget,
            ]
            .align_y(Alignment::Center)
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 6.0, left: 0.0 })
            .width(Fill),
            iced::widget::text(playlist.name.clone())
                .size(t.sm())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright }))
                .wrapping(iced::widget::text::Wrapping::None),
        ]
        .spacing(0)
        .width(Fill),
    ]
    .width(Fill);

    let open_label = if glass { "Open →" } else { "Open >>" };
    let open = button(
        iced::widget::text(open_label)
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.accent } else { t.border_bright })),
    )
    .padding(0)
    .on_press(Message::SelectPlaylist(Some(playlist.id.clone())))
    .style(|_, _| button::Style {
        background: None,
        text_color: Color::WHITE,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    });

    let delete_content: Element<'a, Message> = if glass {
        icon(icons::TRASH, 12.5, c(g.text_muted))
    } else {
        iced::widget::text("Delete")
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(t.danger))
            .into()
    };
    let delete = button(delete_content)
        .padding(if glass { 0.0 } else { 4.0 })
        .on_press(Message::DeletePlaylist(playlist.id.clone()))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            if glass {
                button::Style {
                    background: if hovered {
                        Some(Background::Color(Color::from_rgba8(239, 68, 68, 0.13)))
                    } else {
                        None
                    },
                    text_color: if hovered {
                        Color::from_rgb8(248, 113, 113)
                    } else {
                        c(g.text_muted)
                    },
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            } else {
                button::Style {
                    background: None,
                    text_color: if hovered { Color::from_rgb8(252, 165, 165) } else { c(t.danger) },
                    border: Border {
                        color: if hovered { Color::from_rgb8(127, 29, 29) } else { Color::TRANSPARENT },
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        });

    let delete: Element<'a, Message> = if glass {
        delete.width(26).height(26).into()
    } else {
        delete.into()
    };
    let bottom: Element<'a, Message> = if glass {
        container(
            row![open, space().width(Fill), delete]
                .align_y(Alignment::Center)
                .padding(iced::Padding {
                    top: t.s(0.625),
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .width(Fill),
        )
        .into()
    } else {
        container(
            row![open, space().width(Fill), delete]
                .align_y(Alignment::Center)
                .padding(iced::Padding {
                    top: t.s(0.5),
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .width(Fill),
        )
        .style(move |_| container::Style {
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
    };

    let show_icon = glass;
    let mut content_children: Vec<Element<'a, Message>> = Vec::new();
    if show_icon {
        content_children.push(
            container(icon(icons::LIST_MUSIC, 17.0, c(g.text)))
                .width(38)
                .height(38)
                .center_x(Length::Fixed(38.0))
                .center_y(Length::Fixed(38.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(g.row))),
                    border: Border {
                        color: c(g.border),
                        width: 1.0,
                        radius: 13.0.into(),
                    },
                    shadow: Shadow {
                        color: c(g.highlight),
                        offset: Vector::new(0.0, 1.0),
                        blur_radius: 0.0,
                    },
                    ..Default::default()
                })
                .into(),
        );
    }
    content_children.push(top.into());

    let card_body = column![
        row(content_children)
            .spacing(t.s(0.75))
            .align_y(Alignment::Start)
            .width(Fill),
        bottom,
    ]
    .spacing(t.s(0.75))
    .width(Fill);

    let select_btn = button(card_body)
        .width(Fill)
        .padding(t.s(if glass { 1.0 } else { 0.875 }))
        .on_press(Message::SelectPlaylist(Some(playlist.id.clone())))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            if glass {
                button::Style {
                    background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                    text_color: c(g.text),
                    border: Border {
                        color: c(if hovered { g.accent } else { g.border }),
                        width: 1.0,
                        radius: 18.0.into(),
                    },
                    shadow: Shadow {
                        color: if hovered { c(g.accent_glow) } else { c(g.highlight) },
                        offset: Vector::new(0.0, if hovered { 4.0 } else { 1.0 }),
                        blur_radius: if hovered { 12.0 } else { 0.0 },
                    },
                    snap: true,
                }
            } else {
                button::Style {
                    background: Some(Background::Color(c(if is_queue {
                        t.panel
                    } else if hovered {
                        t.hover
                    } else {
                        t.panel
                    }))),
                    text_color: c(t.text),
                    border: Border {
                        color: c(if is_queue { t.border_bright } else if hovered { t.border_bright } else { t.border }),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        });

    container(select_btn).width(Fill).into()
}

fn selected_playlist_view<'a>(
    app: &'a App,
    playlist: &'a crate::backend::models::library::Playlist,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let back = button(
        iced::widget::text(if glass {
            "← Back to playlists"
        } else {
            "<< Back to playlists"
        })
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { g.text_muted } else { t.text_muted })),
    )
    .padding(iced::Padding { top: 4.0, right: 10.0, bottom: 4.0, left: 10.0 })
    .on_press(Message::SelectPlaylist(None))
    .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status));

    let tracks_len = playlist.track_ids.len();
    let playable_count = playlist
        .track_ids
        .iter()
        .filter(|id| {
            app.tracks
                .iter()
                .find(|track| &track.id == *id)
                .map(|track| crate::state::is_playable(track))
                .unwrap_or(false)
        })
        .count();
    let is_active_queue = app.queue_playlist_id.as_deref() == Some(playlist.id.as_str());

    let active_badge: Element<'_, Message> = if is_active_queue {
        container(
            iced::widget::text("PLAYING FROM THIS PLAYLIST")
                .size(10.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.accent } else { t.border_bright })),
        )
        .padding(iced::Padding { top: 2.0, right: 6.0, bottom: 2.0, left: 6.0 })
        .style(move |_: &iced::Theme| container::Style {
            border: Border {
                color: c(if glass { g.accent } else { t.border_bright }),
                width: 1.0,
                radius: if glass { 999.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        })
        .into()
    } else {
        space().width(0).into()
    };
    let name_widget: Element<'_, Message> = if app.playlist_renaming.as_deref() == Some(playlist.id.as_str()) {
        let input = text_input("", &app.playlist_rename_value).id("aurora-playlist-rename")
            .on_input(Message::RenameValueChanged)
            .on_submit(Message::RenameCommit)
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .size(t.sm())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Bold))
            .width(240)
            .style(input_style(t, mode, false, !glass));
        row![
            input,
            button(iced::widget::text("Save").size(11.0).font(ui_regular(app.settings.ui_mode)).color(c(if glass { g.text_bright } else { t.text_bright })))
                .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
                .on_press(Message::RenameCommit)
                .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status)),
            button(iced::widget::text("Cancel").size(11.0).font(ui_regular(app.settings.ui_mode)).color(c(if glass { g.text_muted } else { t.text_muted })))
                .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
                .on_press(Message::RenameCancel)
                .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            iced::widget::text(playlist.name.clone())
                .size(t.base())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Bold))
                .color(c(if glass { g.text_bright } else { t.text_bright })),
            button(
                iced::widget::text(if glass { "Rename" } else { "[ Rename ]" })
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text } else { t.text_muted }))
            )
            .padding(iced::Padding { top: 4.0, right: 10.0, bottom: 4.0, left: 10.0 })
            .on_press(Message::RenameStart(playlist.id.clone()))
            .style(move |_, status| btn_style(t, mode, if glass { ButtonKind::Pill } else { ButtonKind::Subtle }, status)),
            active_badge,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    };

    let mut left_children: Vec<Element<'_, Message>> = vec![
        iced::widget::text("ACTIVE PLAYLIST")
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text_muted } else { t.text_dim }))
            .into(),
        name_widget,
        iced::widget::text(format!(
            "{tracks_len} {}{}",
            if tracks_len == 1 { "track" } else { "tracks" },
            if is_active_queue { " · active playback queue" } else { "" }
        ))
        .size(11.0)
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { g.text_muted } else { t.text_muted }))
        .into(),
    ];
    let _ = &mut left_children;
    let left = column(left_children).spacing(4).width(Fill);

    let mut right_children: Vec<Element<'_, Message>> = Vec::new();
    if playable_count > 0 {
        let play_all = button(
            iced::widget::text(if glass { "Play All" } else { "[ Play All ]" })
                .size(t.xs())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.accent_contrast } else { t.text_bright })),
        )
        .padding(iced::Padding {
            top: t.s(0.375),
            right: t.s(0.875),
            bottom: t.s(0.375),
            left: t.s(0.875),
        })
        .on_press(Message::PlayPlaylist(playlist.id.clone()))
        .style(move |_, _| {
            if glass {
                button::Style {
                    background: Some(Background::Color(c(g.accent))),
                    text_color: c(g.accent_contrast),
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() },
                    shadow: Shadow::default(),
                    snap: true,
                }
            } else {
                button::Style {
                    background: Some(Background::Color(c(t.invert_bg))),
                    text_color: c(t.invert_text),
                    border: Border { color: c(t.border_bright), width: 1.0, radius: 0.0.into() },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        });
        right_children.push(play_all.into());
    }
    let sync = button(
        iced::widget::text(if glass { "Sync to Device" } else { "[ Sync to Device ]" })
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text } else { t.text_muted })),
    )
    .padding(iced::Padding {
        top: t.s(0.375),
        right: t.s(0.875),
        bottom: t.s(0.375),
        left: t.s(0.875),
    })
    .on_press(Message::Toast("Offline playlist sync not yet ported in native build".to_string()))
    .style(move |_, status| btn_style(t, mode, if glass { ButtonKind::Pill } else { ButtonKind::Subtle }, status));
    right_children.push(sync.into());
    let right = row(right_children).spacing(8).align_y(Alignment::Center);

    let header = container(
        row![left, right]
            .spacing(t.s(1.0))
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));

    let mut children: Vec<Element<'_, Message>> = vec![
        container(back).width(Fill).into(),
        header.into(),
    ];

    if tracks_len > 0 && playable_count == 0 {
        children.push(
            container(
                iced::widget::text(
                    "This playlist has no playable audio yet. Imported Spotify metadata rows need to be matched and downloaded first.",
                )
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(Color::from_rgb8(253, 230, 138)),
            )
            .padding(iced::Padding { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 })
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(69, 26, 3, 0.3))),
                border: Border {
                    color: Color::from_rgb8(120, 53, 15),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
    }

    if tracks_len == 0 {
        let empty = container(
            column![
                iced::widget::text("Playlist is empty.")
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text } else { t.text_bright })),
                iced::widget::text(format!(
                    "Add tracks using the {} button in the library.",
                    if glass { "plus" } else { "[+PL]" }
                ))
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .padding(t.s(1.5))
        .width(Fill)
        .center_x(Fill)
        .style(move |_| panel_style(t, mode, false));
        children.push(empty.into());
    } else {
        let help = iced::widget::text("Drag rows to reorder. The playback queue follows this order.")
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text_muted } else { t.text_dim }));
        let mut list_children: Vec<Element<'_, Message>> = vec![help.into()];
        let entries = |id: &str| -> Vec<(String, String)> {
            playlist
                .entry_ids
                .iter()
                .cloned()
                .zip(playlist.track_ids.iter().cloned())
                .filter(|(_, track_id)| track_id == id || true)
                .collect()
        };
        let all_entries = entries("");
        let visible: Vec<&(String, String)> = all_entries.iter().take(app.playlist_visible_count).collect();
        for (i, (entry_id, track_id)) in visible.iter().enumerate() {
            let track = app.tracks.iter().find(|track| &track.id == track_id);
            let is_imported = track.map(|t| t.source == "imported").unwrap_or(false);
            let missing = track.is_none();
            let playable = track.map(crate::state::is_playable).unwrap_or(false);
            let is_current = is_active_queue
                && app.current_entry_id.as_deref() == Some(entry_id.as_str());
            let is_playing = is_current && app.playback.is_playing;

            let index_el: Element<'_, Message> = if is_current {
                icon(if is_playing { icons::PLAY_FILLED } else { icons::PAUSE_FILLED }, 12.0, c(if glass { g.accent } else { t.border_bright }))
            } else {
                iced::widget::text(format!("{:02}", i + 1))
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text_muted } else { t.text_dim }))
                    .into()
            };

            let title = track.map(|t| t.title.clone()).unwrap_or_else(|| "Missing track".to_string());
            let subtitle = match track {
                Some(t) => format!(
                    "{}{}",
                    t.author,
                    t.album.as_deref().map(|a| format!(" — {a}")).unwrap_or_default()
                ),
                None => "This entry references a track that is no longer in your library.".to_string(),
            };

            let up = button(
                iced::widget::text("↑")
                    .size(if glass { 13.0 } else { 11.0 })
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text } else { t.text_muted })),
            )
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .on_press_maybe(if i == 0 {
                None
            } else {
                Some(Message::MovePlaylistEntry {
                    playlist_id: playlist.id.clone(),
                    from: i,
                    to: i - 1,
                })
            })
            .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status));

            let down = button(
                iced::widget::text("↓")
                    .size(if glass { 13.0 } else { 11.0 })
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text } else { t.text_muted })),
            )
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .on_press_maybe(if i + 1 >= all_entries.len() {
                None
            } else {
                Some(Message::MovePlaylistEntry {
                    playlist_id: playlist.id.clone(),
                    from: i,
                    to: i + 1,
                })
            })
            .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status));

            let remove_content: Element<'_, Message> = if glass {
                icon(icons::TRASH, 12.5, c(g.text_muted))
            } else {
                iced::widget::text("Remove")
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(t.danger))
                    .into()
            };
            let remove = button(remove_content)
                .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
                .on_press(Message::RemovePlaylistEntry {
                    playlist_id: playlist.id.clone(),
                    entry_id: entry_id.clone(),
                })
                .style(move |_, status| {
                    if glass {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: if hovered {
                                Some(Background::Color(Color::from_rgba8(239, 68, 68, 0.13)))
                            } else {
                                None
                            },
                            text_color: if hovered {
                                Color::from_rgb8(248, 113, 113)
                            } else {
                                c(g.text_muted)
                            },
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 999.0.into(),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        }
                    } else {
                        btn_style(t, mode, ButtonKind::Danger, status)
                    }
                });

            let mut row_children: Vec<Element<'_, Message>> = vec![
                iced::widget::text("⋮⋮")
                    .size(t.sm())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .into(),
                container(index_el).width(Length::Fixed(t.s(2.0))).into(),
                column![
                    iced::widget::text(title)
                        .size(t.xs())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text_bright } else { t.text_bright }))
                        .wrapping(iced::widget::text::Wrapping::None),
                    iced::widget::text(subtitle)
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted }))
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .spacing(2)
                .width(Fill)
                .into(),
            ];
            if is_imported {
                row_children.push(
                    container(
                        iced::widget::text("Imported")
                            .size(10.0)
                            .font(ui_regular(app.settings.ui_mode))
                            .color(c(if glass { g.text_muted } else { t.text_dim })),
                    )
                    .padding(iced::Padding { top: 2.0, right: 6.0, bottom: 2.0, left: 6.0 })
                    .style(move |_| container::Style {
                        border: Border { color: c(if glass { g.border } else { t.border }), width: 1.0, radius: 0.0.into() },
                        ..Default::default()
                    })
                    .into(),
                );
            }
            row_children.push(
                iced::widget::text(format_duration(track.map(|t| t.duration).unwrap_or(0)))
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .into(),
            );
            row_children.push(up.into());
            row_children.push(down.into());
            row_children.push(remove.into());

            let row_widget = container(
                row(row_children)
                    .spacing(t.s(0.75))
                    .align_y(Alignment::Center)
                    .padding(iced::Padding {
                        top: t.s(0.625),
                        right: t.s(0.625),
                        bottom: t.s(0.625),
                        left: t.s(0.625),
                    })
                    .width(Fill),
            )
            .width(Fill)
            .style(move |_| {
                container::Style {
                    text_color: Some(c(if glass { g.text } else { t.text })),
                    background: Some(Background::Color(c(if glass {
                        if is_current { g.accent_soft } else { g.row }
                    } else if is_current {
                        t.hover
                    } else {
                        t.panel
                    }))),
                    border: Border {
                        color: c(if is_current {
                            if glass { g.accent } else { t.border_bright }
                        } else if glass {
                            g.border
                        } else {
                            t.border
                        }),
                        width: 1.0,
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                    },
                    shadow: if glass {
                        Shadow {
                            color: c(if is_current { g.accent_glow } else { g.highlight }),
                            offset: Vector::new(0.0, if is_current { 0.0 } else { 1.0 }),
                            blur_radius: if is_current { 10.0 } else { 0.0 },
                        }
                    } else {
                        Shadow::default()
                    },
                    snap: true,
                }
            });

            let wrapper: Element<'_, Message> = iced::widget::mouse_area(row_widget)
                .on_press(Message::PlayPlaylistEntry { playlist_id: playlist.id.clone(), entry_id: entry_id.clone() })
                .on_right_press(Message::OpenContextMenu { track_id: track_id.clone(), source: ContextSource::Playlist, playlist_id: Some(playlist.id.clone()) })
                .into();
            list_children.push(wrapper);
        }
        if all_entries.len() > visible.len() {
            list_children.push(
                container(
                    row![
                        iced::widget::text(format!(
                            "Showing {} of {} entries",
                            visible.len(),
                            all_entries.len()
                        ))
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                        space().width(Fill),
                        button(
                            iced::widget::text(if glass { "Show More" } else { "[ Show More ]" })
                                .size(11.0)
                                .font(ui_regular(app.settings.ui_mode))
                                .color(c(if glass { g.text_bright } else { t.text_bright }))
                        )
                        .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
                        .on_press(Message::PlaylistShowMore)
                        .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status)),
                    ]
                    .align_y(Alignment::Center)
                    .padding(iced::Padding { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 })
                    .width(Fill),
                )
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass { g.row } else { t.panel }))),
                    border: Border { color: c(if glass { g.border } else { t.border }), width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                })
                .into(),
            );
        }
        let list = column(list_children).spacing(t.s(0.25)).width(Fill);
        children.push(
            scrollable(list)
                .height(Length::Fill)
                .width(Fill)
                .style(scroll_style(t, mode))
                .into(),
        );
    }

    column(children).spacing(t.s(1.0)).width(Fill).into()
}
