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
use crate::ui::widgets::{
    anim_button, anim_pill_button, circular_action_button, playlist_cover, AnimButtonKind,
    RowIconKind,
};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let import_btn = anim_pill_button(
        app,
        "playlists-import-csv",
        if glass { "Import Playlist (CSV)" } else { "[ Import Playlist (CSV) ]" },
        AnimButtonKind::Primary,
        false,
        true,
        Some(Message::ImportRequested(ImportKind::Csv)),
    );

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
                anim_pill_button(
                    app,
                    "playlists-dismiss-notice",
                    if glass { "Cancel" } else { "[ Cancel ]" },
                    AnimButtonKind::Subtle,
                    false,
                    true,
                    Some(Message::DismissPlaylistNotice),
                ),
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

    let has_name = !app.playlist_new_name.trim().is_empty();
    let create = anim_pill_button(
        app,
        "playlists-create",
        if glass { "Create Playlist" } else { "[ + Create Playlist ]" },
        AnimButtonKind::Primary,
        false,
        has_name,
        if has_name { Some(Message::CreatePlaylist) } else { None },
    );
    let export = anim_pill_button(
        app,
        "playlists-export-csv",
        if glass { "Export CSV" } else { "[ Export CSV ]" },
        AnimButtonKind::Pill,
        false,
        !app.playlists.is_empty(),
        if app.playlists.is_empty() { None } else { Some(Message::ExportCsv) },
    );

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
    let open = anim_pill_button(
        app,
        &format!("playlist-open-{}", playlist.id),
        open_label,
        AnimButtonKind::Ghost,
        false,
        true,
        Some(Message::SelectPlaylist(Some(playlist.id.clone()))),
    );

    let delete: Element<'a, Message> = if glass {
        circular_action_button(
            app,
            format!("playlist-delete-{}", playlist.id),
            icons::TRASH,
            13.5,
            RowIconKind::Danger,
            false,
            true,
            Some(Message::DeletePlaylist(playlist.id.clone())),
        )
    } else {
        anim_pill_button(
            app,
            &format!("playlist-delete-{}", playlist.id),
            "Delete",
            AnimButtonKind::Danger,
            false,
            true,
            Some(Message::DeletePlaylist(playlist.id.clone())),
        )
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

    let select_btn = anim_button(
        app,
        &format!("playlist-card-{}", playlist.id),
        AnimButtonKind::Card,
        is_queue,
        true,
        t.s(if glass { 1.0 } else { 0.875 }).into(),
        Fill,
        Length::Shrink,
        if glass { 18.0 } else { 0.0 },
        Some(Message::SelectPlaylist(Some(playlist.id.clone()))),
        move |_look| card_body.into(),
    );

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

    let back = anim_pill_button(
        app,
        "playlists-back",
        if glass { "← Back to playlists" } else { "<< Back to playlists" },
        AnimButtonKind::Subtle,
        false,
        true,
        Some(Message::SelectPlaylist(None)),
    );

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
            anim_pill_button(
                app,
                "playlist-rename-save",
                "Save",
                AnimButtonKind::Subtle,
                false,
                true,
                Some(Message::RenameCommit),
            ),
            anim_pill_button(
                app,
                "playlist-rename-cancel",
                "Cancel",
                AnimButtonKind::Subtle,
                false,
                true,
                Some(Message::RenameCancel),
            ),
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
            anim_pill_button(
                app,
                "playlist-rename",
                if glass { "Rename" } else { "[ Rename ]" },
                AnimButtonKind::Pill,
                false,
                true,
                Some(Message::RenameStart(playlist.id.clone())),
            ),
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
        let play_all = anim_pill_button(
            app,
            "playlist-play-all",
            if glass { "Play All" } else { "[ Play All ]" },
            AnimButtonKind::Primary,
            false,
            true,
            Some(Message::PlayPlaylist(playlist.id.clone())),
        );
        right_children.push(play_all.into());
        let shuffle = anim_pill_button(
            app,
            "playlist-shuffle-all",
            if glass { "Shuffle" } else { "[ Shuffle ]" },
            AnimButtonKind::Pill,
            app.shuffle,
            true,
            Some(Message::MobilePlaylistPlayShuffle(playlist.id.clone())),
        );
        right_children.push(shuffle.into());
    }
    let sync = anim_pill_button(
        app,
        "playlist-sync-device",
        if glass { "Sync to Device" } else { "[ Sync to Device ]" },
        AnimButtonKind::Pill,
        false,
        true,
        Some(Message::Toast("Offline playlist sync not yet ported in native build".to_string())),
    );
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
            let row_key = format!("playlist-row-{}-{}", playlist.id, entry_id);
            let row_hover = app.anim_value(&row_key).clamp(0.0, 1.0);

            let title = track.map(|t| t.title.clone()).unwrap_or_else(|| "Missing track".to_string());
            let subtitle = match track {
                Some(t) => format!(
                    "{}{}",
                    t.author,
                    t.album.as_deref().map(|a| format!(" — {a}")).unwrap_or_default()
                ),
                None => "This entry references a track that is no longer in your library.".to_string(),
            };

            let up = circular_action_button(
                app,
                format!("playlist-up-{}-{}", playlist.id, entry_id),
                icons::CHEVRON_UP,
                13.5,
                RowIconKind::Reorder,
                false,
                i > 0,
                if i == 0 {
                    None
                } else {
                    Some(Message::MovePlaylistEntry {
                        playlist_id: playlist.id.clone(),
                        from: i,
                        to: i - 1,
                    })
                },
            );
            let down = circular_action_button(
                app,
                format!("playlist-down-{}-{}", playlist.id, entry_id),
                icons::CHEVRON_DOWN,
                13.5,
                RowIconKind::Reorder,
                false,
                i + 1 < all_entries.len(),
                if i + 1 >= all_entries.len() {
                    None
                } else {
                    Some(Message::MovePlaylistEntry {
                        playlist_id: playlist.id.clone(),
                        from: i,
                        to: i + 1,
                    })
                },
            );
            let remove = circular_action_button(
                app,
                format!("playlist-trash-{}-{}", playlist.id, entry_id),
                icons::TRASH,
                13.5,
                RowIconKind::Danger,
                false,
                true,
                Some(Message::RemovePlaylistEntry {
                    playlist_id: playlist.id.clone(),
                    entry_id: entry_id.clone(),
                }),
            );
            let grip_color = if glass {
                g.text_muted.mix(g.text_bright, 0.22 + 0.55 * row_hover)
            } else {
                t.text_muted.mix(t.text_bright, 0.18 + 0.5 * row_hover)
            };
            let grip: Element<'_, Message> = container(icon(icons::GRIP_VERTICAL, 14.0, c(grip_color)))
                .width(Length::Fixed(18.0))
                .height(Length::Fixed(28.0))
                .center_x(Length::Fixed(18.0))
                .center_y(Length::Fixed(28.0))
                .into();
            let cover = playlist_cover(app, track_id, 38.0, glass, is_current, is_playing);
            let mut row_children: Vec<Element<'_, Message>> = vec![
                grip,
                cover,
                column![
                    iced::widget::text(title)
                        .size(t.xs())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(if is_current && glass {
                            g.accent
                        } else if glass {
                            g.text_bright
                        } else {
                            t.text_bright
                        }))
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
            row_children.push(
                container(
                    iced::widget::text(format_duration(track.map(|t| t.duration).unwrap_or(0)))
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                )
                .height(Length::Fixed(28.0))
                .align_y(Alignment::Center)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 6.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .into(),
            );
            row_children.push(up);
            row_children.push(down);
            row_children.push(remove);

            let row_bg = if is_current {
                g.accent_soft
            } else {
                g.row.mix(g.row_hover, row_hover * if glass { 0.85 } else { 0.0 })
            };
            let row_border = if is_current {
                g.accent
            } else {
                g.border.mix(g.accent, 0.35 * row_hover)
            };
            let row_widget = container(
                row(row_children)
                    .spacing(t.s(0.625))
                    .align_y(Alignment::Center)
                    .padding(iced::Padding {
                        top: t.s(0.5),
                        right: t.s(0.625),
                        bottom: t.s(0.5),
                        left: t.s(0.625),
                    })
                    .width(Fill),
            )
            .width(Fill)
            .style(move |_| {
                container::Style {
                    text_color: Some(c(if glass { g.text } else { t.text })),
                    background: Some(Background::Color(c(if glass {
                        row_bg
                    } else if is_current {
                        t.hover
                    } else {
                        t.panel
                    }))),
                    border: Border {
                        color: c(if glass {
                            row_border
                        } else if is_current {
                            t.border_bright
                        } else {
                            t.border
                        }),
                        width: 1.0,
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                    },
                    shadow: if glass {
                        Shadow {
                            color: c(if is_current {
                                g.accent_glow
                            } else if row_hover > 0.01 {
                                g.accent_glow.with_alpha(g.accent_glow.a * 0.35 * row_hover)
                            } else {
                                g.highlight
                            }),
                            offset: Vector::new(0.0, if is_current { 0.0 } else { 1.0 - row_hover * 0.5 }),
                            blur_radius: if is_current {
                                10.0
                            } else {
                                5.0 * row_hover
                            },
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
                .on_enter(Message::AnimHover { id: row_key.clone(), on: true })
                .on_exit(Message::AnimHover { id: row_key, on: false })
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
                        anim_pill_button(
                            app,
                            "playlist-show-more",
                            if glass { "Show More" } else { "[ Show More ]" },
                            AnimButtonKind::Subtle,
                            false,
                            true,
                            Some(Message::PlaylistShowMore),
                        ),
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
                .id(iced::widget::Id::new("aurora-playlist-entries-scroll"))
                .height(Length::Fill)
                .width(Fill)
                .style(scroll_style(t, mode))
                .into(),
        );
    }

    column(children).spacing(t.s(1.0)).width(Fill).into()
}
