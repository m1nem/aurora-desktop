//! Mobile-first Android shell rendered with iced.
//!
//! Reuses the desktop app state, database, library, playback, lyrics and
//! settings logic, but replaces desktop chrome with a touch-friendly bottom
//! navigation bar, a persistent mini player and a full-screen Now Playing view.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, image, row, scrollable, slider, space, text, text_input,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, FillPortion, Length,
    Shadow, Theme,
};

use crate::backend::android_deps::{DepPhase, FFMPEG_NOTE, JS_RUNTIME_NOTE};
use crate::icons;
use crate::state::{App, Message, PluginKind, Route, SearchMode, format_time};
use crate::theme::{APP_VERSION, Rgba, ThemeId, Tokens, UiMode};
use crate::ui::common::{
    c, icon, input_style, sans, sans_weight, scroll_style, slider_style, truncate, ui_regular,
    ui_weight,
};

#[derive(Clone, Copy)]
enum BtnKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

fn bg(t: Tokens) -> Color {
    c(t.bg)
}

fn panel(t: Tokens) -> Color {
    c(t.panel)
}

fn border(t: Tokens) -> Color {
    c(t.border)
}

fn accent(t: Tokens) -> Color {
    c(t.accent)
}

fn btn_style(t: Tokens, kind: BtnKind) -> impl Fn(&Theme, button::Status) -> button::Style {
    let dark = t.dark;
    move |_, status| {
        if matches!(status, button::Status::Disabled) {
            return button::Style {
                background: Some(Background::Color(panel(t))),
                text_color: c(t.text_muted),
                border: Border {
                    color: c(t.border.with_alpha(0.55)),
                    width: 1.0,
                    radius: 14.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            };
        }
        let pressed = matches!(status, button::Status::Pressed);
        let hovered = matches!(status, button::Status::Hovered);
        let (background, foreground, border_color) = match kind {
            BtnKind::Primary => (
                if pressed {
                    c(t.accent.with_alpha(0.78))
                } else {
                    accent(t)
                },
                c(t.glass.accent_contrast),
                accent(t),
            ),
            BtnKind::Secondary => (
                if pressed || hovered {
                    c(t.hover)
                } else {
                    panel(t)
                },
                c(t.text_bright),
                border(t),
            ),
            BtnKind::Ghost => (
                if pressed || hovered {
                    c(t.hover)
                } else {
                    Color::TRANSPARENT
                },
                c(t.text),
                Color::TRANSPARENT,
            ),
            BtnKind::Danger => (
                c(t.danger.with_alpha(if pressed { 0.24 } else { 0.14 })),
                c(t.danger),
                c(t.danger.with_alpha(0.45)),
            ),
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: foreground,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

fn action_button<'a>(
    label: impl Into<String>,
    message: Option<Message>,
    kind: BtnKind,
    t: Tokens,
    full_width: bool,
) -> Element<'a, Message> {
    let enabled = message.is_some();
    let color = if !enabled {
        c(t.text_muted)
    } else {
        match kind {
            BtnKind::Primary => c(t.glass.accent_contrast),
            BtnKind::Danger => c(t.danger),
            _ => c(t.text_bright),
        }
    };
    let content = container(
        text(label.into())
            .size(14.5)
            .font(sans_weight(iced::font::Weight::Semibold))
            .color(color)
            .wrapping(Wrapping::None)
            .align_x(Alignment::Center)
            .width(Fill),
    )
    .padding([15, 14]);
    let mut element = button(content).style(btn_style(t, kind)).padding(0);
    if full_width {
        element = element.width(Fill);
    }
    element.on_press_maybe(message).into()
}

fn icon_button<'a>(
    svg: &'static [u8],
    message: Option<Message>,
    t: Tokens,
    size: f32,
    kind: BtnKind,
    active: bool,
) -> Element<'a, Message> {
    let color = if active {
        accent(t)
    } else {
        match kind {
            BtnKind::Primary => c(t.glass.accent_contrast),
            BtnKind::Danger => c(t.danger),
            _ => c(t.text_bright),
        }
    };
    let inner = container(icon(svg, size, color))
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .center_x(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0));
    button(inner)
        .style(btn_style(t, kind))
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .padding(0)
        .on_press_maybe(message)
        .into()
}

fn card_style(t: Tokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(panel(t))),
        border: Border {
            color: border(t),
            width: 1.0,
            radius: 18.0.into(),
        },
        ..Default::default()
    }
}

fn header<'a>(app: &App, title: &'a str, subtitle: String) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let logo = icon(icons::LOGO_MARK_SVG, 30.0, accent(t));
    container(
        column![
            row![
                logo,
                text(title)
                    .size(24.0)
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(t.text_bright)),
                space().width(Fill),
                container(
                    text(format!("v{APP_VERSION}"))
                        .size(11.0)
                        .font(sans())
                        .color(c(t.text_muted))
                )
                .padding([4, 9])
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(t.input))),
                    border: Border {
                        color: border(t),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                })
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill),
            text(subtitle)
                .size(13.0)
                .font(ui_regular(mode))
                .color(c(t.text_muted))
                .wrapping(Wrapping::Word),
        ]
        .spacing(6)
        .width(Fill),
    )
    .padding(iced::Padding { top: 4.0, right: 4.0, bottom: 12.0, left: 4.0 })
    .width(Fill)
    .into()
}

fn cover_box<'a>(app: &'a App, track_id: Option<&str>, size: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let radius = if size > 120.0 { 24.0 } else { 12.0 };
    let handle = track_id.and_then(|id| app.thumbnails.get(id));
    let inner: Element<'a, Message> = if let Some(handle) = handle {
        image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        container(icon(icons::MUSIC, size * 0.42, accent(t)))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .into()
    };
    container(inner)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(t.input))),
            border: Border {
                color: border(t),
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        })
        .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let insets = app.safe_insets;

    let content: Element<'_, Message> = if app.mobile_now_playing {
        now_playing(app)
    } else {
        let mut body = column![route_view(app)].width(Fill).height(Fill);
        if app.current.is_some() {
            body = body.push(mini_player(app));
        }
        body = body.push(bottom_nav(app));
        body.into()
    };

    let toast_banner: Option<Element<'_, Message>> = app.toasts.last().map(|toast| {
        let id = toast.id;
        let message = toast.message.clone();
        button(
            container(
                text(message)
                    .size(13.0)
                    .font(sans())
                    .color(c(t.text_bright))
                    .wrapping(Wrapping::Word),
            )
            .padding([10, 12])
            .width(Fill),
        )
        .on_press(Message::DismissToast(id))
        .style(move |_, _| button::Style {
            background: Some(Background::Color(c(t.panel))),
            text_color: c(t.text_bright),
            border: Border {
                color: accent(t),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        })
        .padding(0)
        .width(Fill)
        .into()
    });

    let root_column = if let Some(banner) = toast_banner {
        column![
            container(banner).padding(iced::Padding { top: 8.0, right: 12.0, bottom: 0.0, left: 12.0 }).width(Fill),
            content
        ]
        .width(Fill)
        .height(Fill)
    } else {
        column![content].width(Fill).height(Fill)
    };

    container(root_column)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: insets.top,
            right: insets.right,
            bottom: insets.bottom,
            left: insets.left,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(bg(t))),
            text_color: Some(c(t.text)),
            ..Default::default()
        })
        .into()
}

fn route_view(app: &App) -> Element<'_, Message> {
    match &app.route {
        Route::Search => search_view(app),
        Route::Playlists => playlists_view(app),
        Route::Settings | Route::Marketplace | Route::Developers => settings_view(app),
        Route::Home | Route::Library | Route::Track(_) => library_view(app),
    }
}

fn library_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let filter = app.library_filter.trim().to_lowercase();
    let tracks: Vec<&crate::backend::models::track::Track> = app
        .tracks
        .iter()
        .filter(|track| {
            filter.is_empty()
                || track.title.to_lowercase().contains(&filter)
                || track.author.to_lowercase().contains(&filter)
        })
        .collect();

    let scan_label = if app.device_audio_scanning {
        "Scanning…"
    } else {
        "Import audio"
    };
    let controls = row![
        action_button(
            scan_label,
            if app.device_audio_scanning {
                None
            } else {
                Some(Message::MobileScanDeviceAudio)
            },
            BtnKind::Primary,
            t,
            false,
        ),
        action_button(
            "Recover files",
            Some(Message::RecoverRequested),
            BtnKind::Secondary,
            t,
            false,
        ),
    ]
    .spacing(10)
    .width(Fill);

    let input = text_input("Filter library…", &app.library_filter)
        .on_input(Message::LibraryFilterChanged)
        .padding([13, 14])
        .size(15.0)
        .font(sans())
        .style(input_style(t, mode, true, false));

    let mut list = column![].spacing(8).width(Fill);
    if tracks.is_empty() {
        list = list.push(
            container(
                column![
                    icon(icons::LIBRARY, 34.0, c(t.text_muted)),
                    text(if app.tracks.is_empty() {
                        "Your library is empty"
                    } else {
                        "No tracks match this filter"
                    })
                    .size(16.0)
                    .font(sans_weight(iced::font::Weight::Semibold))
                    .color(c(t.text_bright)),
                    text(if app.tracks.is_empty() {
                        "Import audio from device storage or search and download tracks."
                    } else {
                        "Try a different filter."
                    })
                    .size(13.0)
                    .font(sans())
                    .color(c(t.text_muted))
                    .align_x(Alignment::Center),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .padding(24)
            .width(Fill)
            .style(card_style(t)),
        );
    }
    for track in tracks.into_iter().take(400) {
        let is_current = app.current.as_ref().map(|current| current.id == track.id).unwrap_or(false);
        let cover = cover_box(app, Some(&track.id), 48.0);
        let title_color = if is_current { accent(t) } else { c(t.text_bright) };
        let info = column![
            truncate(
                track.title.clone(),
                15.0,
                if is_current {
                    t.accent
                } else {
                    t.text_bright
                },
                sans_weight(iced::font::Weight::Semibold),
                210.0,
            ),
            truncate(track.author.clone(), 13.0, t.text_muted, sans(), 210.0),
        ]
        .spacing(2)
        .width(Fill);
        let duration = text(format_time(track.duration as f64))
            .size(12.0)
            .font(sans())
            .color(c(t.text_muted));
        let _ = title_color;
        let body = row![cover, info, duration]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Fill);
        let row_button: Element<'_, Message> =
            button(container(body).padding([8, 10]).width(Fill))
                .on_press(Message::PlayTrack(track.id.clone()))
                .style(move |_, status| {
                    let active = matches!(status, button::Status::Pressed | button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if is_current {
                            c(t.accent.with_alpha(0.12))
                        } else if active {
                            c(t.hover)
                        } else {
                            Color::TRANSPARENT
                        })),
                        text_color: c(t.text),
                        border: Border {
                            color: if is_current {
                                c(t.accent.with_alpha(0.35))
                            } else {
                                c(t.border.with_alpha(0.55))
                            },
                            width: 1.0,
                            radius: 16.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                })
                .padding(0)
                .width(Fill)
                .into();
        list = list.push(row_button);
    }

    let summary = format!("{} track(s) in library", app.tracks.len());
    scrollable(
        column![
            header(app, "Library", summary),
            controls,
            input,
            container(list).padding([4, 0]).width(Fill),
            space().height(16),
        ]
        .spacing(12)
        .width(Fill)
        .padding(iced::Padding { top: 8.0, right: 14.0, bottom: 12.0, left: 14.0 }),
    )
    .height(Fill)
    .width(Fill)
    .style(scroll_style(t, mode))
    .into()
}

fn search_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let external = app.search_mode == SearchMode::External;

    let mode_row = row![
        action_button(
            "YouTube Music",
            Some(Message::SearchModeChanged(SearchMode::Music)),
            if !external { BtnKind::Primary } else { BtnKind::Secondary },
            t,
            true,
        ),
        action_button(
            "YouTube",
            Some(Message::SearchModeChanged(SearchMode::External)),
            if external { BtnKind::Primary } else { BtnKind::Secondary },
            t,
            true,
        ),
    ]
    .spacing(10)
    .width(Fill);

    let input_row = row![
        container(
            text_input(if external { "Search YouTube…" } else { "Search YouTube Music…" }, &app.search_query)
                .on_input(Message::SearchQueryChanged)
                .on_submit(Message::SearchSubmit)
                .padding([13, 14])
                .size(15.0)
                .font(sans())
                .style(input_style(t, mode, true, false))
        )
        .width(FillPortion(3)),
        container(action_button(
            if app.search_loading { "Searching…" } else { "Search" },
            if app.search_loading { None } else { Some(Message::SearchSubmit) },
            BtnKind::Primary,
            t,
            true,
        ))
        .width(FillPortion(1)),
    ]
    .spacing(10)
    .width(Fill)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(8).width(Fill);
    if external && !app.settings.plugins.yt_dlp {
        list = list.push(
            container(
                text("Enable the YouTube Downloader plugin in Settings, or install yt-dlp from Install dependencies.")
                    .size(13.0)
                    .font(sans())
                    .color(c(t.text_muted)),
            )
            .padding(14)
            .width(Fill)
            .style(card_style(t)),
        );
    }
    if let Some(error) = &app.search_error {
        list = list.push(
            container(text(error.clone()).size(13.0).font(sans()).color(c(t.danger)))
                .padding(14)
                .width(Fill)
                .style(card_style(t)),
        );
    }
    if let Some(notice) = &app.search_notice {
        list = list.push(
            container(text(notice.clone()).size(13.0).font(sans()).color(c(t.text_muted)))
                .padding(14)
                .width(Fill)
                .style(card_style(t)),
        );
    }
    if app.search_loading {
        list = list.push(
            container(text("Searching…").size(14.0).font(sans()).color(c(t.text_muted)))
                .padding(20)
                .center_x(Fill)
                .width(Fill)
                .style(card_style(t)),
        );
    }
    if let Some(results) = &app.search_results {
        if results.is_empty() && !app.search_loading {
            list = list.push(
                container(text("No results").size(14.0).font(sans()).color(c(t.text_muted)))
                    .padding(20)
                    .width(Fill)
                    .style(card_style(t)),
            );
        }
        for item in results.iter().take(50) {
            let job = app.download_jobs.get(&item.id);
            let downloading = job
                .map(|job| job.status == crate::state::DownloadStatus::Downloading)
                .unwrap_or(false);
            let completed = job
                .map(|job| job.status == crate::state::DownloadStatus::Completed)
                .unwrap_or(false);
            let label = if completed {
                "Added"
            } else if downloading {
                "Downloading"
            } else if app.downloading_id.as_deref() == Some(item.id.as_str()) {
                "Working…"
            } else {
                "Download"
            };
            let can_press = !downloading && !completed && app.downloading_id.is_none();
            let info = column![
                text(item.title.clone())
                    .size(15.0)
                    .font(sans_weight(iced::font::Weight::Semibold))
                    .color(c(t.text_bright))
                    .wrapping(Wrapping::Word),
                text(format!("{} · {}", item.author, format_time(item.duration as f64)))
                    .size(12.5)
                    .font(sans())
                    .color(c(t.text_muted)),
            ]
            .spacing(3)
            .width(Fill);
            let row_body = row![
                container(icon(icons::MUSIC, 22.0, accent(t)))
                    .width(42.0)
                    .height(42.0)
                    .center_x(Length::Fixed(42.0))
                    .center_y(Length::Fixed(42.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(t.accent.with_alpha(0.12)))),
                        border: Border {
                            color: c(t.accent.with_alpha(0.3)),
                            width: 1.0,
                            radius: 10.0.into(),
                        },
                        ..Default::default()
                    }),
                info,
                action_button(
                    label,
                    if can_press {
                        Some(Message::DownloadSingle(item.id.clone()))
                    } else {
                        None
                    },
                    if completed { BtnKind::Secondary } else { BtnKind::Primary },
                    t,
                    false,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill);
            list = list.push(
                container(row_body)
                    .padding(10)
                    .width(Fill)
                    .style(card_style(t)),
            );
        }
    }

    scrollable(
        column![
            header(app, "Search & Download", "Find tracks on YouTube Music or YouTube.".to_string()),
            mode_row,
            input_row,
            list,
            space().height(16),
        ]
        .spacing(12)
        .width(Fill)
        .padding(iced::Padding { top: 8.0, right: 14.0, bottom: 12.0, left: 14.0 }),
    )
    .height(Fill)
    .width(Fill)
    .style(scroll_style(t, mode))
    .into()
}

fn playlists_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let mut list = column![].spacing(10).width(Fill);
    if app.playlists.is_empty() {
        list = list.push(
            container(
                column![
                    icon(icons::LIST_MUSIC, 34.0, c(t.text_muted)),
                    text("No playlists yet")
                        .size(16.0)
                        .font(sans_weight(iced::font::Weight::Semibold))
                        .color(c(t.text_bright)),
                    text("Create playlists from the desktop app or import a CSV playlist.")
                        .size(13.0)
                        .font(sans())
                        .color(c(t.text_muted))
                        .align_x(Alignment::Center),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .padding(24)
            .width(Fill)
            .style(card_style(t)),
        );
    }
    for playlist in &app.playlists {
        let selected = app.selected_playlist.as_deref() == Some(playlist.id.as_str());
        let count = playlist.track_ids.len();
        let header_row = row![
            container(icon(icons::LIST_MUSIC, 22.0, accent(t)))
                .width(42.0)
                .height(42.0)
                .center_x(Length::Fixed(42.0))
                .center_y(Length::Fixed(42.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(t.accent.with_alpha(0.12)))),
                    border: Border {
                        color: c(t.accent.with_alpha(0.3)),
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    ..Default::default()
                }),
            column![
                text(playlist.name.clone())
                    .size(16.0)
                    .font(sans_weight(iced::font::Weight::Semibold))
                    .color(c(t.text_bright)),
                text(format!("{count} track(s)"))
                    .size(12.5)
                    .font(sans())
                    .color(c(t.text_muted)),
            ]
            .spacing(2)
            .width(Fill),
            icon_button(
                icons::PLAY_FILLED,
                Some(Message::PlayPlaylist(playlist.id.clone())),
                t,
                18.0,
                BtnKind::Primary,
                false,
            ),
            icon_button(
                if selected { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN },
                Some(Message::SelectPlaylist(if selected {
                    None
                } else {
                    Some(playlist.id.clone())
                })),
                t,
                18.0,
                BtnKind::Secondary,
                false,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill);
        let mut card = column![header_row].spacing(8).width(Fill);
        if selected {
            if playlist.track_ids.is_empty() {
                card = card.push(text("Empty playlist").size(13.0).font(sans()).color(c(t.text_muted)));
            }
            for (index, track_id) in playlist.track_ids.iter().take(100).enumerate() {
                let Some(track) = app.tracks.iter().find(|track| &track.id == track_id) else {
                    continue;
                };
                let entry_id = playlist.entry_ids.get(index).cloned().unwrap_or_default();
                let track_row = row![
                    cover_box(app, Some(&track.id), 40.0),
                    column![
                        text(track.title.clone())
                            .size(14.0)
                            .font(sans_weight(iced::font::Weight::Medium))
                            .color(c(t.text_bright))
                            .wrapping(Wrapping::None),
                        text(track.author.clone())
                            .size(12.0)
                            .font(sans())
                            .color(c(t.text_muted))
                            .wrapping(Wrapping::None),
                    ]
                    .spacing(1)
                    .width(Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Fill);
                let message = if entry_id.is_empty() {
                    Message::PlayTrack(track.id.clone())
                } else {
                    Message::PlayPlaylistEntry {
                        playlist_id: playlist.id.clone(),
                        entry_id,
                    }
                };
                card = card.push(
                    button(track_row)
                        .on_press(message)
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(match status {
                                button::Status::Pressed | button::Status::Hovered => c(t.hover),
                                _ => Color::TRANSPARENT,
                            })),
                            text_color: c(t.text),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 10.0.into(),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        })
                        .padding([6, 4])
                        .width(Fill),
                );
            }
        }
        list = list.push(
            container(card)
                .padding(12)
                .width(Fill)
                .style(card_style(t)),
        );
    }

    scrollable(
        column![
            header(app, "Playlists", format!("{} playlist(s)", app.playlists.len())),
            list,
            space().height(16),
        ]
        .spacing(12)
        .width(Fill)
        .padding(iced::Padding { top: 8.0, right: 14.0, bottom: 12.0, left: 14.0 }),
    )
    .height(Fill)
    .width(Fill)
    .style(scroll_style(t, mode))
    .into()
}

fn settings_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let deps = &app.deps_status;
    let busy = app.deps_busy;

    let status_color = match deps.phase {
        DepPhase::Installed => t.accent,
        DepPhase::UpdateAvailable => Rgba::rgb(245, 158, 11),
        DepPhase::Error => t.danger,
        _ => t.text_bright,
    };

    let mut dep_details = column![
        text(deps.status_text())
            .size(16.0)
            .font(sans_weight(iced::font::Weight::Semibold))
            .color(c(status_color))
            .wrapping(Wrapping::Word),
    ]
    .spacing(6)
    .width(Fill);

    if let Some(version) = &deps.version {
        dep_details = dep_details.push(
            text(format!("Installed version: {version}"))
                .size(13.0)
                .font(sans())
                .color(c(t.text_muted)),
        );
    }
    if let Some(latest) = &deps.latest_version {
        dep_details = dep_details.push(
            text(format!("Latest official release: {latest}"))
                .size(13.0)
                .font(sans())
                .color(c(t.text_muted)),
        );
    }
    if deps.size_bytes > 0 {
        dep_details = dep_details.push(
            text(format!(
                "Size: {:.2} MB",
                deps.size_bytes as f64 / 1_048_576.0
            ))
            .size(13.0)
            .font(sans())
            .color(c(t.text_muted)),
        );
    }
    if let Some(checksum) = &deps.checksum {
        let short: String = checksum.chars().take(16).collect();
        dep_details = dep_details.push(
            text(format!("SHA-256: {short}…"))
                .size(12.0)
                .font(sans())
                .color(c(t.text_muted)),
        );
    }
    if deps.phase == DepPhase::Downloading {
        let ratio = match deps.total_bytes {
            Some(total) if total > 0 => (deps.received_bytes as f32 / total as f32).clamp(0.0, 1.0),
            _ => 0.0,
        };
        dep_details = dep_details.push(
            slider(0.0..=1.0, ratio, |_| Message::Noop)
                .step(0.01_f32)
                .style(slider_style(t, mode))
                .width(Fill),
        );
    }
    if let Some(error) = &deps.error {
        dep_details = dep_details.push(
            container(
                text(error.clone())
                    .size(12.5)
                    .font(sans())
                    .color(c(t.danger))
                    .wrapping(Wrapping::Word),
            )
            .padding(10)
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.danger.with_alpha(0.10)))),
                border: Border {
                    color: c(t.danger.with_alpha(0.35)),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    let install_msg = if busy {
        None
    } else {
        match deps.phase {
            DepPhase::Installed => Some(Message::MobileDepsRefresh),
            DepPhase::UpdateAvailable => Some(Message::MobileDepsInstall),
            _ => Some(Message::MobileDepsInstall),
        }
    };
    let install_label = match deps.phase {
        DepPhase::Installed => "Check for updates",
        DepPhase::UpdateAvailable => "Update yt-dlp",
        DepPhase::Downloading => "Downloading…",
        DepPhase::Verifying => "Verifying…",
        DepPhase::Removing => "Removing…",
        _ => "Install yt-dlp",
    };
    let remove_msg = if busy || !deps.installed {
        None
    } else {
        Some(Message::MobileDepsRemove)
    };
    let dep_buttons = row![
        container(action_button(
            install_label,
            install_msg,
            BtnKind::Primary,
            t,
            true
        ))
        .width(FillPortion(2)),
        container(action_button(
            "Remove",
            remove_msg,
            BtnKind::Danger,
            t,
            true
        ))
        .width(FillPortion(1)),
    ]
    .spacing(10)
    .width(Fill);

    let deps_card = container(
        column![
            row![
                icon(icons::PACKAGE, 24.0, accent(t)),
                text("Install dependencies")
                    .size(18.0)
                    .font(sans_weight(iced::font::Weight::Bold))
                    .color(c(t.text_bright)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            text("yt-dlp (pure Python) is downloaded at runtime, verified with SHA-256 and loaded by the embedded Python interpreter. The base APK does not contain yt-dlp.")
                .size(13.0)
                .font(sans())
                .color(c(t.text_muted))
                .wrapping(Wrapping::Word),
            dep_details,
            dep_buttons,
            text(JS_RUNTIME_NOTE)
                .size(12.0)
                .font(sans())
                .color(c(t.text_muted))
                .wrapping(Wrapping::Word),
            text(FFMPEG_NOTE)
                .size(12.0)
                .font(sans())
                .color(c(t.text_muted))
                .wrapping(Wrapping::Word),
            action_button(
                "Install optional FFmpeg helper APK",
                Some(Message::MobileInstallCompanionHelper),
                BtnKind::Secondary,
                t,
                true,
            ),
        ]
        .spacing(10)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(card_style(t));

    let appearance = container(
        column![
            text("Appearance")
                .size(16.0)
                .font(sans_weight(iced::font::Weight::Semibold))
                .color(c(t.text_bright)),
            row![
                action_button(
                    "Liquid Glass",
                    Some(Message::SetUiMode(UiMode::Glass)),
                    if mode == UiMode::Glass { BtnKind::Primary } else { BtnKind::Secondary },
                    t,
                    true,
                ),
                action_button(
                    "Audio Terminal",
                    Some(Message::SetUiMode(UiMode::Terminal)),
                    if mode == UiMode::Terminal { BtnKind::Primary } else { BtnKind::Secondary },
                    t,
                    true,
                ),
            ]
            .spacing(10)
            .width(Fill),
            row![
                action_button(
                    if app.settings.glass_effects { "Glass effects: On" } else { "Glass effects: Off" },
                    Some(Message::SetGlassEffects(!app.settings.glass_effects)),
                    BtnKind::Secondary,
                    t,
                    true,
                ),
                action_button(
                    if app.settings.animations_enabled { "Animations: On" } else { "Animations: Off" },
                    Some(Message::SetAnimations(!app.settings.animations_enabled)),
                    BtnKind::Secondary,
                    t,
                    true,
                ),
            ]
            .spacing(10)
            .width(Fill),
        ]
        .spacing(10)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(card_style(t));

    let themes: Vec<Element<'_, Message>> = ThemeId::ALL
        .into_iter()
        .map(|theme_id| {
            let preset = theme_id.preset();
            let active = app.settings.theme == theme_id;
            let swatch_color = crate::theme::hex(preset.accent);
            let label_color = if active { t.accent } else { t.text };
            let swatch = container(space())
                .width(18.0)
                .height(18.0)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(
                        swatch_color.r,
                        swatch_color.g,
                        swatch_color.b,
                    ))),
                    border: Border {
                        color: border(t),
                        width: 1.0,
                        radius: 5.0.into(),
                    },
                    ..Default::default()
                });
            button(
                container(
                    row![
                        swatch,
                        text(preset.name)
                            .size(14.0)
                            .font(sans_weight(iced::font::Weight::Medium))
                            .color(c(label_color)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([12, 12])
                .width(Fill),
            )
            .on_press(Message::SetTheme(theme_id))
            .style(btn_style(t, if active { BtnKind::Primary } else { BtnKind::Secondary }))
            .padding(0)
            .width(Fill)
            .into()
        })
        .collect();
    let theme_card = container(
        column![
            text("Theme")
                .size(16.0)
                .font(sans_weight(iced::font::Weight::Semibold))
                .color(c(t.text_bright)),
            column(themes).spacing(8).width(Fill),
        ]
        .spacing(10)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(card_style(t));

    let plugin_enabled = app.settings.plugins.yt_dlp;
    let plugins_card = container(
        column![
            text("Plugins & Storage")
                .size(16.0)
                .font(sans_weight(iced::font::Weight::Semibold))
                .color(c(t.text_bright)),
            action_button(
                if plugin_enabled {
                    "YouTube Downloader: Enabled"
                } else {
                    "YouTube Downloader: Disabled"
                },
                Some(Message::TogglePlugin(PluginKind::YtDlp)),
                if plugin_enabled { BtnKind::Primary } else { BtnKind::Secondary },
                t,
                true,
            ),
            action_button(
                if app.settings.plugins.lyrics_overlay {
                    "Lyrics lookup: Enabled"
                } else {
                    "Lyrics lookup: Disabled"
                },
                Some(Message::TogglePlugin(PluginKind::LyricsOverlay)),
                BtnKind::Secondary,
                t,
                true,
            ),
            text("App data (private storage)")
                .size(12.5)
                .font(sans())
                .color(c(t.text_muted)),
            text(app.paths.data_dir.to_string_lossy().to_string())
                .size(11.0)
                .font(sans())
                .color(c(t.text_muted))
                .wrapping(Wrapping::WordOrGlyph),
            action_button(
                "Recover managed media files",
                Some(Message::RecoverRequested),
                BtnKind::Secondary,
                t,
                true,
            ),
        ]
        .spacing(10)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(card_style(t));

    scrollable(
        column![
            header(
                app,
                "Settings",
                "Mobile preferences and runtime dependencies.".to_string()
            ),
            deps_card,
            appearance,
            theme_card,
            plugins_card,
            space().height(16),
        ]
        .spacing(12)
        .width(Fill)
        .padding(iced::Padding { top: 8.0, right: 14.0, bottom: 12.0, left: 14.0 }),
    )
    .height(Fill)
    .width(Fill)
    .style(scroll_style(t, mode))
    .into()
}

fn mini_player(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let track = app.current.as_ref();
    let track_id = track.map(|track| track.id.as_str());
    let title = track
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "Nothing playing".to_string());
    let artist = track
        .map(|track| track.author.clone())
        .unwrap_or_default();
    let cover = cover_box(app, track_id, 46.0);
    let info = column![
        truncate(title, 14.5, t.text_bright, sans_weight(iced::font::Weight::Semibold), 190.0),
        truncate(artist, 12.5, t.text_muted, sans(), 190.0),
    ]
    .spacing(2)
    .width(Fill);
    let open = button(row![cover, info].spacing(10).align_y(Alignment::Center).width(Fill))
        .on_press(Message::MobileOpenNowPlaying)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: c(t.text),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        })
        .padding([6, 4])
        .width(Fill);
    let play_icon = if app.playback.is_playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let controls = row![
        icon_button(
            play_icon,
            Some(Message::PlayPause),
            t,
            18.0,
            BtnKind::Primary,
            false
        ),
        icon_button(
            icons::SKIP_FORWARD,
            Some(Message::Next),
            t,
            18.0,
            BtnKind::Ghost,
            false
        ),
    ]
    .spacing(6);
    container(
        row![open, controls]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .padding([8, 12])
    .width(Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(panel(t))),
        border: Border {
            color: border(t),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn bottom_nav(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let items: [(&'static [u8], &'static str, Route, bool); 4] = [
        (
            icons::LIBRARY,
            "Library",
            Route::Library,
            matches!(app.route, Route::Home | Route::Library | Route::Track(_)),
        ),
        (
            icons::SEARCH,
            "Search",
            Route::Search,
            matches!(app.route, Route::Search),
        ),
        (
            icons::LIST_MUSIC,
            "Playlists",
            Route::Playlists,
            matches!(app.route, Route::Playlists),
        ),
        (
            icons::SETTINGS,
            "Settings",
            Route::Settings,
            matches!(
                app.route,
                Route::Settings | Route::Marketplace | Route::Developers
            ),
        ),
    ];
    let buttons: Vec<Element<'_, Message>> = items
        .into_iter()
        .map(|(svg, label, route, active)| {
            let color = if active { accent(t) } else { c(t.text_muted) };
            let content = column![
                icon(svg, 22.0, color),
                text(label)
                    .size(11.0)
                    .font(sans_weight(iced::font::Weight::Medium))
                    .color(color),
            ]
            .spacing(4)
            .align_x(Alignment::Center);
            button(
                container(content)
                    .width(Fill)
                    .height(Length::Fixed(60.0))
                    .center_x(Fill)
                    .center_y(Length::Fixed(60.0)),
            )
            .on_press(Message::Route(route))
            .style(move |_, status| {
                let pressed = matches!(status, button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if active {
                        c(t.accent.with_alpha(0.14))
                    } else if pressed {
                        c(t.hover)
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: color,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 14.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .padding(0)
            .width(Fill)
            .height(Length::Fixed(60.0))
            .into()
        })
        .collect();

    container(row(buttons).spacing(4).width(Fill))
        .padding([6, 8])
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(t.panel))),
            border: Border {
                color: border(t),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn now_playing(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let track = app.current.as_ref();
    let track_id = track.map(|track| track.id.as_str());
    let title = track
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "Nothing playing".to_string());
    let artist = track
        .map(|track| track.author.clone())
        .unwrap_or_default();
    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        track.map(|track| track.duration as f64).unwrap_or(0.0)
    };
    let position = app
        .pending_seek
        .map(|value| value as f64)
        .unwrap_or(app.playback.position)
        .clamp(0.0, duration.max(0.0));
    let cover_size = (app.window_size.width - 72.0).clamp(180.0, 340.0);

    let top_bar = row![
        icon_button(
            icons::ARROW_LEFT,
            Some(Message::MobileCloseNowPlaying),
            t,
            22.0,
            BtnKind::Ghost,
            false,
        ),
        text("Now Playing")
            .size(16.0)
            .font(sans_weight(iced::font::Weight::Semibold))
            .color(c(t.text_bright)),
        space().width(Fill),
        icon_button(
            icons::AUDIO_LINES,
            Some(if app.lyrics.open {
                Message::CloseLyrics
            } else {
                Message::OpenLyrics
            }),
            t,
            20.0,
            if app.lyrics.open { BtnKind::Primary } else { BtnKind::Ghost },
            app.lyrics.open,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    let cover = container(cover_box(app, track_id, cover_size))
        .width(Fill)
        .center_x(Fill);

    let titles = column![
        text(title)
            .size(22.0)
            .font(sans_weight(iced::font::Weight::Bold))
            .color(c(t.text_bright))
            .align_x(Alignment::Center)
            .wrapping(Wrapping::Word)
            .width(Fill),
        text(artist)
            .size(15.0)
            .font(sans())
            .color(c(t.text_muted))
            .align_x(Alignment::Center)
            .wrapping(Wrapping::Word)
            .width(Fill),
    ]
    .spacing(4)
    .width(Fill);

    let seek = slider(0.0..=duration.max(1.0) as f32, position as f32, Message::SeekChanged)
        .step(0.5_f32)
        .on_release(Message::SeekCommit)
        .style(slider_style(t, mode))
        .width(Fill);
    let times = row![
        text(format_time(position))
            .size(12.0)
            .font(sans())
            .color(c(t.text_muted)),
        space().width(Fill),
        text(format_time(duration))
            .size(12.0)
            .font(sans())
            .color(c(t.text_muted)),
    ]
    .width(Fill);

    let play_icon = if app.playback.is_playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let transport = row![
        icon_button(
            icons::SHUFFLE,
            Some(Message::ToggleShuffle),
            t,
            20.0,
            if app.shuffle { BtnKind::Primary } else { BtnKind::Ghost },
            app.shuffle,
        ),
        icon_button(
            icons::SKIP_BACK,
            Some(Message::Previous),
            t,
            22.0,
            BtnKind::Ghost,
            false,
        ),
        icon_button(play_icon, Some(Message::PlayPause), t, 26.0, BtnKind::Primary, false),
        icon_button(
            icons::SKIP_FORWARD,
            Some(Message::Next),
            t,
            22.0,
            BtnKind::Ghost,
            false,
        ),
        icon_button(
            match app.repeat {
                crate::state::RepeatMode::One => icons::REPEAT_ONE,
                _ => icons::REPEAT,
            },
            Some(Message::CycleRepeat),
            t,
            20.0,
            if app.repeat != crate::state::RepeatMode::Off {
                BtnKind::Primary
            } else {
                BtnKind::Ghost
            },
            app.repeat != crate::state::RepeatMode::Off,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);

    let volume = row![
        icon(icons::VOLUME_2, 18.0, c(t.text_muted)),
        slider(0.0..=1.0, app.volume, Message::VolumeChanged)
            .step(0.01_f32)
            .style(slider_style(t, mode))
            .width(Fill),
        text(format!("{}%", (app.volume * 100.0).round() as u32))
            .size(12.0)
            .font(sans())
            .color(c(t.text_muted)),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut body = column![
        top_bar,
        cover,
        titles,
        column![seek, times].spacing(4).width(Fill),
        transport,
        volume,
    ]
    .spacing(16)
    .width(Fill)
    .align_x(Alignment::Center);

    if app.lyrics.open {
        body = body.push(lyrics_panel(app));
    } else {
        body = body.push(
            action_button(
                "Show lyrics",
                Some(Message::OpenLyrics),
                BtnKind::Secondary,
                t,
                true,
            ),
        );
    }
    body = body.push(action_button(
        "Queue / close player",
        Some(Message::MobileCloseNowPlaying),
        BtnKind::Ghost,
        t,
        true,
    ));

    scrollable(
        container(body)
            .padding(iced::Padding { top: 8.0, right: 18.0, bottom: 20.0, left: 18.0 })
            .width(Fill),
    )
    .height(Fill)
    .width(Fill)
    .style(scroll_style(t, mode))
    .into()
}

fn lyrics_panel(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let position = app.playback.position.max(0.0);
    let mut content = column![].spacing(10).width(Fill);
    if app.lyrics.loading {
        content = content.push(
            text("Loading lyrics…")
                .size(14.0)
                .font(sans())
                .color(c(t.text_muted)),
        );
    } else if let Some(error) = &app.lyrics.error {
        content = content.push(
            text(error.clone())
                .size(13.0)
                .font(sans())
                .color(c(t.danger))
                .wrapping(Wrapping::Word),
        );
    } else if let Some(parsed) = &app.lyrics.parsed {
        let active = parsed
            .lines
            .iter()
            .rposition(|line| line.time <= position + 0.25)
            .unwrap_or(0);
        for (index, line) in parsed.lines.iter().enumerate() {
            let is_active = index == active;
            let text_value = if line.text.trim().is_empty() {
                "♪".to_string()
            } else {
                line.text.clone()
            };
            content = content.push(
                text(text_value)
                    .size(if is_active { 19.0 } else { 15.5 })
                    .font(if is_active {
                        sans_weight(iced::font::Weight::Semibold)
                    } else {
                        sans()
                    })
                    .color(if is_active {
                        accent(t)
                    } else {
                        c(t.text_muted)
                    })
                    .align_x(Alignment::Center)
                    .wrapping(Wrapping::Word)
                    .width(Fill),
            );
        }
    } else if !app.lyrics.raw.trim().is_empty() {
        content = content.push(
            text(app.lyrics.raw.clone())
                .size(15.0)
                .font(sans())
                .color(c(t.text))
                .align_x(Alignment::Center)
                .wrapping(Wrapping::Word)
                .width(Fill),
        );
    } else {
        content = content.push(
            text("No lyrics loaded. Tap the lyrics button or retry.")
                .size(13.0)
                .font(sans())
                .color(c(t.text_muted))
                .align_x(Alignment::Center)
                .width(Fill),
        );
    }
    container(content)
        .padding(16)
        .width(Fill)
        .style(card_style(t))
        .into()
}
