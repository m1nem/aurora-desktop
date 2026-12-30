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
use crate::ui::widgets::{
    add_to_playlist_button, add_to_playlist_panel, anim_button, anim_pill_button,
    circular_action_button, track_art, with_context_menu, AnimButtonKind, RowIconKind,
};

pub fn view(app: &App) -> Element<'_, Message> {
    match app.settings.ui_mode {
        UiMode::Glass => glass_library(app),
        UiMode::Terminal => terminal_library(app),
    }
}

fn import_buttons<'a>(app: &'a App) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let recover = anim_pill_button(
        app,
        "library-recover-mp3",
        if glass { "Recover MP3s" } else { "[ Recover MP3s ]" },
        AnimButtonKind::Pill,
        false,
        true,
        Some(Message::RecoverRequested),
    );
    let import = anim_pill_button(
        app,
        "library-import-mp3",
        if glass { "Import MP3" } else { "[ + Import MP3 ]" },
        AnimButtonKind::Pill,
        false,
        true,
        Some(Message::ImportRequested(ImportKind::Files)),
    );
    let folder = anim_pill_button(
        app,
        "library-import-folder",
        if glass { "Import Folder" } else { "[ + Folder ]" },
        AnimButtonKind::Pill,
        false,
        true,
        Some(Message::ImportRequested(ImportKind::Folder)),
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
            anim_pill_button(
                app,
                "library-sort",
                format!("Sort: {}", app.library_sort.label()),
                AnimButtonKind::Subtle,
                false,
                true,
                Some(Message::CycleLibrarySort),
            ),
            anim_pill_button(
                app,
                "filter-liked",
                if app.liked_only { "♥ Liked" } else { "♡ Liked" },
                AnimButtonKind::Pill,
                app.liked_only,
                true,
                Some(Message::ToggleLikedFilter),
            ),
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
            let show_more: Element<'_, Message> = anim_pill_button(
                app,
                "library-show-more",
                if glass { "Show More" } else { "[ Show More ]" },
                AnimButtonKind::Subtle,
                false,
                true,
                Some(Message::LibraryShowMore),
            );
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
        scrollable(rows)
            .id(iced::widget::Id::new("aurora-library-scroll"))
            .height(Fill)
            .width(Fill)
            .style(scroll_style(t, app.settings.ui_mode)),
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

    let info_row = row![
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
    .width(Fill);
    let info = anim_button(
        app,
        &format!("library-row-{}", track.id),
        AnimButtonKind::Ghost,
        false,
        !imported,
        iced::Padding::ZERO,
        Fill,
        Length::Shrink,
        if glass { 10.0 } else { 0.0 },
        if imported {
            None
        } else {
            Some(Message::PlayTrack(track.id.clone()))
        },
        move |_look| info_row.into(),
    );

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
        container(
            iced::widget::text(format_duration(track.duration))
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(muted_color)),
        )
        .height(Length::Fixed(28.0))
        .align_y(Alignment::Center)
        .padding(iced::Padding {
            top: 1.0,
            right: 8.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into(),
    );
    actions.push(add_to_playlist_button(app, &track.id, glass, glass));

    if glass {
        let play_icon = if is_current && is_playing {
            icons::PAUSE_FILLED
        } else {
            icons::PLAY_FILLED
        };
        actions.push(circular_action_button(
            app,
            format!("library-play-{}", track.id),
            play_icon,
            13.5,
            RowIconKind::Neutral,
            is_current,
            !imported,
            if imported {
                None
            } else {
                Some(Message::PlayTrack(track.id.clone()))
            },
        ));
        if allow_remove && !imported {
            actions.push(circular_action_button(
                app,
                format!("library-trash-{}", track.id),
                icons::TRASH,
                13.5,
                RowIconKind::Danger,
                false,
                true,
                Some(Message::RemoveTrack(track.id.clone())),
            ));
        }
    } else {
        let play_label = if imported {
            "[ No Audio ]"
        } else if is_current && is_playing {
            "[ Pause ]"
        } else {
            "[ Play ]"
        };
        let play_btn = anim_pill_button(
            app,
            &format!("library-term-play-{}", track.id),
            play_label,
            AnimButtonKind::Subtle,
            false,
            !imported,
            if imported {
                None
            } else {
                Some(Message::PlayTrack(track.id.clone()))
            },
        );
        actions.push(play_btn.into());
        if allow_remove && !imported {
            let del = anim_pill_button(
                app,
                &format!("library-term-del-{}", track.id),
                "[ Del ]",
                AnimButtonKind::Danger,
                false,
                true,
                Some(Message::RemoveTrack(track.id.clone())),
            );
            actions.push(del.into());
        }
    }

    let actions_col: Element<'a, Message> = row(actions)
        .spacing(6)
        .align_y(Alignment::Center)
        .into();
    let row_content = row![info, actions_col]
        .spacing(8)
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
