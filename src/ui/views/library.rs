use iced::widget::{button, column, container, row, scrollable, space, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, ContextSource, ImportKind, Message, format_duration};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, panel_style, regular, row_card_style, scroll_style, txt, ui_regular, ui_weight, weight,
};
use crate::ui::widgets::{add_to_playlist_button, add_to_playlist_panel, track_art, with_context_menu};

pub fn view(app: &App) -> Element<'_, Message> {
    match app.settings.ui_mode {
        UiMode::Glass => glass_library(app),
        UiMode::Terminal => terminal_library(app),
    }
}

fn import_buttons(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let btn = |label: &'static str, msg: Message| -> Element<'static, Message> {
        button(
            iced::widget::text(label)
                .size(t.xs())
                .font(if glass {
                    ui_weight(app.settings.ui_mode, iced::font::Weight::Medium)
                } else {
                    ui_weight(app.settings.ui_mode, iced::font::Weight::Medium)
                })
                .color(c(if glass { t.glass.text } else { t.glass.text })),
        )
        .padding(iced::Padding {
            top: if glass { t.s(0.5) } else { t.s(0.375) },
            right: if glass { t.s(1.0) } else { t.s(0.75) },
            bottom: if glass { t.s(0.5) } else { t.s(0.375) },
            left: if glass { t.s(1.0) } else { t.s(0.75) },
        })
        .on_press(msg)
        .style(move |_, status| {
            if glass {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if hovered {
                        t.glass.row_hover
                    } else {
                        t.glass.row
                    }))),
                    text_color: c(t.glass.text),
                    border: Border {
                        color: c(if hovered {
                            t.glass.accent
                        } else {
                            t.glass.border_strong
                        }),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow {
                        color: c(t.glass.highlight),
                        offset: Vector::new(0.0, 1.0),
                        blur_radius: 0.0,
                    },
                    snap: true,
                }
            } else {
                btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status)
            }
        })
        .into()
    };
    let recover = btn(
        if glass { "Recover MP3s" } else { "[ Recover MP3s ]" },
        Message::RecoverRequested,
    );
    let import = btn(
        if glass { "Import MP3" } else { "[ + Import MP3 ]" },
        Message::ImportRequested(ImportKind::Files),
    );
    let folder = btn(
        if glass { "Import Folder" } else { "[ + Folder ]" },
        Message::ImportRequested(ImportKind::Folder),
    );
    row![recover, import, folder]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
}

fn glass_library(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let g = t.glass;

    let header = container(
        row![
            iced::widget::text(
                "Your local tracks, downloads and imported audio in one place."
            )
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(g.text_muted))
            .width(Fill),
            import_buttons(app),
        ]
        .spacing(t.s(1.0))
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, UiMode::Glass, false));

    let panel = track_list(app, true);

    column![header, panel]
        .spacing(t.s(1.0))
        .width(Fill)
        .into()
}

fn terminal_library(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let header = container(
        row![
            column![
                iced::widget::text("Music Library")
                    .size(t.base())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Bold))
                    .color(c(t.text_bright)),
                iced::widget::text(
                    "All locally indexed audio tracks, downloaded MP3s, and uploaded files."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_muted)),
            ]
            .spacing(4)
            .width(Fill),
            import_buttons(app),
        ]
        .spacing(t.s(1.0))
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, UiMode::Terminal, false));

    let panel = track_list(app, true);

    column![header, panel]
        .spacing(t.s(1.0))
        .width(Fill)
        .into()
}

fn track_list<'a>(app: &'a App, allow_remove: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let visible_all: Vec<&crate::backend::models::track::Track> = app.visible_tracks();
    let total_filtered = visible_all.len();
    let visible: Vec<&crate::backend::models::track::Track> = visible_all
        .into_iter()
        .take(app.library_visible_count)
        .collect();

    let count_widget: Element<'_, Message> = if glass {
        container(
            iced::widget::text(format!(
                "{} track{}",
                total_filtered,
                if total_filtered == 1 { "" } else { "s" }
            ))
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(g.text)),
        )
        .padding(iced::Padding {
            top: 4.0,
            right: 10.0,
            bottom: 4.0,
            left: 10.0,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.row))),
            border: Border {
                color: c(g.border),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(g.highlight),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            ..Default::default()
        })
        .into()
    } else {
        iced::widget::text(format!(
            "({} track{})",
            total_filtered,
            if total_filtered == 1 { "" } else { "s" }
        ))
        .size(11.0)
        .font(ui_regular(app.settings.ui_mode))
        .color(c(t.text_muted))
        .into()
    };

    let filter: Element<'_, Message> = if glass {
        let input = text_input("Filter title or artist...", &app.library_filter).id("aurora-library-filter")
            .on_input(Message::LibraryFilterChanged)
            .padding(iced::Padding {
                top: t.s(0.25),
                right: t.s(0.5),
                bottom: t.s(0.25),
                left: 0.0,
            })
            .size(12.0)
            .font(ui_regular(app.settings.ui_mode))
            .width(t.s(11.5))
            .style(move |_, _| iced::widget::text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                icon: c(g.text_muted),
                placeholder: c(g.text_muted),
                value: c(g.text),
                selection: c(g.accent_soft),
            });
        container(
            row![
                icon(icons::SEARCH, 14.0, c(g.text_muted)),
                input,
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding(iced::Padding {
            top: 2.0,
            right: 10.0,
            bottom: 2.0,
            left: 12.0,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.input))),
            border: Border {
                color: c(g.border),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(g.highlight),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            ..Default::default()
        })
        .into()
    } else {
        let input = text_input("Filter title or artist...", &app.library_filter).id("aurora-library-filter")
            .on_input(Message::LibraryFilterChanged)
            .padding(iced::Padding {
                top: t.s(0.25),
                right: t.s(0.5),
                bottom: t.s(0.25),
                left: t.s(0.5),
            })
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .width(200)
            .style(input_style(t, UiMode::Terminal, false, true));
        row![
            iced::widget::text("Filter:")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_muted)),
            input
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    };

    let header_row = container(
        row![
            iced::widget::text("Music Library")
                .size(t.sm())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text } else { t.text_bright })),
            count_widget,
            space().width(Fill),
            button(
                iced::widget::text(format!("Sort: {}", app.library_sort.label()))
                    .size(11.0).font(ui_regular(app.settings.ui_mode)).color(c(if glass { g.text_muted } else { t.text_muted })),
            ).padding([4, 8]).on_press(Message::CycleLibrarySort).style(move |_, status| btn_style(t, app.settings.ui_mode, ButtonKind::Subtle, status)),
            button(
                iced::widget::text(if app.liked_only { "♥ Liked" } else { "♡ Liked" })
                    .size(11.0).font(ui_regular(app.settings.ui_mode)).color(c(if app.liked_only { if glass { g.accent } else { t.border_bright } } else if glass { g.text_muted } else { t.text_muted })),
            ).padding([4, 8]).on_press(Message::ToggleLikedFilter).style(move |_, status| btn_style(t, app.settings.ui_mode, ButtonKind::Subtle, status)),
            if app.tracks.is_empty() {
                Element::from(space().width(0))
            } else {
                filter
            },
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 0.0,
        bottom: t.s(0.625),
        left: 0.0,
    })
    .style(move |_| {
        if glass {
            container::Style::default()
        } else {
            container::Style {
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            }
        }
    });

    let mut rows = column(Vec::new()).spacing(t.s(0.25)).width(Fill);
    for (idx, track) in visible.iter().enumerate() {
        rows = rows.push(track_row(app, track, idx, allow_remove));
        if app.add_menu_track.as_deref() == Some(track.id.as_str()) {
            rows = rows.push(add_to_playlist_panel(app, &track.id));
        }
    }
    if !app.tracks.is_empty() && visible.is_empty() {
        let empty: Element<'_, Message> = container(
            iced::widget::text(format!("No tracks matching “{}”.", app.library_filter))
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
        )
        .padding(t.s(1.0))
        .width(Fill)
        .style(move |_: &iced::Theme| panel_style(t, app.settings.ui_mode, false))
        .into();
        rows = rows.push(empty);
    }

    if app.tracks.is_empty() {
        let empty_body: Element<'_, Message> = if glass {
            column![
                icon(icons::SEARCH, 24.0, c(g.accent)),
                iced::widget::text("No tracks found in library.")
                    .size(t.sm())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(g.text)),
                iced::widget::text("Import MP3 files from your disk or search YouTube to add music.")
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(g.text_muted)),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .into()
        } else {
            column![
                iced::widget::text("No tracks found in library.")
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(t.text_bright)),
                iced::widget::text("Import MP3 files from your disk or search YouTube to add music.")
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(t.text_muted)),
            ]
            .spacing(4)
            .align_x(Alignment::Center)
            .into()
        };
        let empty = container(empty_body)
            .padding(t.s(1.5))
            .width(Fill)
            .center_x(Fill)
            .style(move |_: &iced::Theme| panel_style(t, app.settings.ui_mode, false));
        rows = rows.push(empty);
    } else {
        if total_filtered > visible.len() {
            let show_more: Element<'_, Message> = button(
                iced::widget::text(if glass { "Show More" } else { "[ Show More ]" })
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
            )
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .on_press(Message::LibraryShowMore)
            .style(move |_: &iced::Theme, status| btn_style(t, app.settings.ui_mode, ButtonKind::Subtle, status))
            .into();
            let more = container(
                row![
                    iced::widget::text(format!(
                        "Showing {} of {} tracks",
                        visible.len(),
                        total_filtered
                    ))
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(g.text_muted)),
                    space().width(Fill),
                    show_more,
                ]
                .align_y(Alignment::Center)
                .padding(iced::Padding { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 })
                .width(Fill),
            )
            .style(move |_| container::Style {
                background: Some(Background::Color(c(g.row))),
                border: Border {
                    color: c(g.border),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            });
            rows = rows.push(more);
        }
    }

    let body = column![
        header_row,
        scrollable(rows).height(Fill).width(Fill).style(scroll_style(t, app.settings.ui_mode)),
    ]
    .spacing(t.s(0.75))
    .width(Fill);

    container(body)
        .padding(t.s(1.0))
        .width(Fill)
        .height(Length::Fill)
        .style(move |_| panel_style(t, app.settings.ui_mode, false))
        .into()
}

fn track_row<'a>(
    app: &'a App,
    track: &crate::backend::models::track::Track,
    idx: usize,
    allow_remove: bool,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let is_current = app
        .current
        .as_ref()
        .map(|current| current.id == track.id)
        .unwrap_or(false);
    let is_playing = is_current && app.playback.is_playing;
    let imported = track.source == "imported";

    let index_el: Element<'a, Message> = if is_current {
        row![
            icon(if is_playing { icons::PLAY_FILLED } else { icons::PAUSE_FILLED }, 12.0, c(if glass { g.accent } else { t.border_bright })),
            iced::widget::text(format!("{:02}", idx + 1))
                .size(t.xs())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.accent } else { t.border_bright })),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    } else {
        iced::widget::text(format!("{:02}", idx + 1))
            .size(t.xs())
            .font(if glass {
                ui_regular(app.settings.ui_mode)
            } else {
                ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold)
            })
            .color(c(if glass { g.text_muted } else { t.text_dim }))
            .into()
    };

    let title_color = if glass { g.text_bright } else { t.text_bright };
    let muted_color = if glass { g.text_muted } else { t.text_muted };

    let info = button(
        row![
            container(index_el).width(Length::Fixed(t.s(2.0))),
            track_art(app, &track.id, t.s(2.25), glass),
            column![
                iced::widget::text(track.title.clone())
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(title_color))
                    .wrapping(iced::widget::text::Wrapping::None),
                iced::widget::text(format!(
                    "{}{}",
                    track.author,
                    track
                        .album
                        .as_deref()
                        .map(|album| format!(" — {album}"))
                        .unwrap_or_default()
                ))
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(muted_color))
                .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding(0)
    .on_press_maybe(if imported {
        None
    } else {
        Some(Message::PlayTrack(track.id.clone()))
    })
    .style(move |_, _| button::Style {
        background: None,
        text_color: c(title_color),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    });

    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    if imported {
        actions.push(
            container(
                iced::widget::text("Imported")
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(muted_color)),
            )
            .padding(iced::Padding { top: 2.0, right: 6.0, bottom: 2.0, left: 6.0 })
            .style(move |_| container::Style {
                border: Border {
                    color: c(if glass { g.border } else { t.border }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
    }
    actions.push(
        iced::widget::text(format_duration(track.duration))
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(muted_color))
            .into(),
    );
    actions.push(add_to_playlist_button(app, &track.id, glass, glass));

    let play_disabled = imported;
    let play_content: Element<'a, Message> = if glass {
        icon(
            if is_current && is_playing {
                icons::PAUSE_FILLED
            } else {
                icons::PLAY_FILLED
            },
            12.0,
            c(if is_current {
                g.accent_contrast
            } else {
                g.text
            }),
        )
    } else {
        iced::widget::text(if imported {
            "[ No Audio ]"
        } else if is_current && is_playing {
            "[ Pause ]"
        } else {
            "[ Play ]"
        })
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if imported { t.text_dim } else { t.text }))
        .into()
    };
    let mut play_btn = button(play_content).on_press_maybe(if play_disabled {
        None
    } else {
        Some(Message::PlayTrack(track.id.clone()))
    });
    if glass {
        play_btn = play_btn
            .width(26)
            .height(26)
            .padding(7)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if is_current {
                        g.accent
                    } else if hovered {
                        g.accent_soft
                    } else {
                        g.row.with_alpha(0.72)
                    }))),
                    text_color: c(if is_current {
                        g.accent_contrast
                    } else if hovered {
                        g.accent
                    } else {
                        g.text
                    }),
                    border: Border {
                        color: if is_current {
                            Color::TRANSPARENT
                        } else if hovered {
                            c(g.accent)
                        } else {
                            c(g.border.with_alpha(0.65))
                        },
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: if is_current {
                        Shadow {
                            color: c(g.accent_glow),
                            offset: Vector::new(0.0, 0.0),
                            blur_radius: 12.0,
                        }
                    } else {
                        Shadow::default()
                    },
                    snap: true,
                }
            });
    } else {
        play_btn = play_btn
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status));
    }
    actions.push(play_btn.into());

    if allow_remove && !imported {
        let del_content: Element<'a, Message> = if glass {
            icon(icons::TRASH, 12.5, c(g.text_muted))
        } else {
            iced::widget::text("[ Del ]")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.danger))
                .into()
        };
        let del = button(del_content)
            .on_press(Message::RemoveTrack(track.id.clone()))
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
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hovered {
                            Color::from_rgb8(220, 38, 38)
                        } else {
                            c(t.panel)
                        })),
                        text_color: if hovered {
                            Color::BLACK
                        } else {
                            Color::from_rgb8(248, 113, 113)
                        },
                        border: Border {
                            color: Color::from_rgb8(127, 29, 29),
                            width: 1.0,
                            radius: 0.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                }
            });
        let del = if glass {
            del.width(26).height(26).padding(0)
        } else {
            del.padding(iced::Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 6.0 })
        };
        actions.push(del.into());
    }

    let actions_col: Element<'a, Message> = row(actions).into();
    let row_content = row![info, actions_col]
        .spacing(6)
        .align_y(Alignment::Center);

    let row = container(
        container(
            row_content.padding(iced::Padding { top: t.s(0.625), right: t.s(0.625), bottom: t.s(0.625), left: t.s(0.625) }).width(Fill),
        )
        .width(Fill)
        .style(move |_| row_card_style(t, app.settings.ui_mode, is_current)),
    ).width(Fill);
    with_context_menu(row.into(), &track.id, ContextSource::Library, None)
}
