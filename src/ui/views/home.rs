use iced::widget::{button, column, container, row, space, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, ContextSource, Message, Route, format_duration};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, panel_style, regular, row_card_style, sans, sans_weight, txt, weight,
};
use crate::ui::widgets::{add_to_playlist_button, add_to_playlist_panel, track_art, with_context_menu};

const WAVE_BARS: [f32; 16] = [8.0, 14.0, 22.0, 30.0, 18.0, 34.0, 46.0, 28.0, 52.0, 38.0, 24.0, 44.0, 32.0, 20.0, 12.0, 7.0];

pub fn view(app: &App) -> Element<'_, Message> {
    match app.settings.ui_mode {
        UiMode::Glass => glass_home(app),
        UiMode::Terminal => terminal_home(app),
    }
}

fn quota_card<'a>(
    app: &App,
    route: Route,
    icon_name: &str,
    title: &'static str,
    desc: String,
) -> Element<'a, Message> {
    let t = app.tokens;
    let g = t.glass;
    let badge_size = t.s(2.5);
    let badge = container(icon(
        icons::by_name(icon_name).unwrap_or(icons::HOUSE),
        t.s(1.125),
        c(g.text),
    ))
    .width(Length::Fixed(badge_size))
    .height(Length::Fixed(badge_size))
    .center_x(Length::Fixed(badge_size))
    .center_y(Length::Fixed(badge_size))
    .style(move |_| container::Style {
        background: Some(Background::Color(c(g.row))),
        border: Border {
            color: c(g.border),
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: c(g.highlight),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 0.0,
        },
        ..Default::default()
    });
    let card_key = format!("card-{}", route.label());
    let hover_t = app.anim_value(&card_key);
    let content = row![
        badge,
        column![
            iced::widget::text(title)
                .size(13.0)
                .font(sans_weight(iced::font::Weight::Semibold))
                .color(c(g.text)),
            container(
                iced::widget::text(desc)
                    .size(11.0)
                    .font(sans())
                    .color(c(g.text_muted))
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .width(Fill)
            .clip(true)
            .padding(iced::Padding {
                top: 0.0,
                right: 4.0,
                bottom: 0.0,
                left: 0.0,
            }),
        ]
        .spacing(2)
        .width(Fill),
    ]
    .spacing(t.s(0.75))
    .align_y(Alignment::Center)
    .width(Fill);

    let card = button(content)
        .width(Fill)
        .padding(iced::Padding {
            top: t.s(0.75) + 0.0,
            right: t.s(0.85),
            bottom: t.s(0.75) + 2.0 * hover_t,
            left: t.s(0.85),
        })
        .on_press(Message::Route(route))
        .style(move |_, _| {
            let h = hover_t.clamp(0.0, 1.0);
            button::Style {
                background: Some(Background::Color(c(g.row.mix(g.row_hover, h)))),
                text_color: c(g.text),
                border: Border {
                    color: c(g.border.mix(g.accent, h)),
                    width: 1.0,
                    radius: 18.0.into(),
                },
                shadow: Shadow {
                    color: c(g.highlight.mix(g.accent_glow, h)),
                    offset: Vector::new(0.0, 1.0 + 3.0 * h),
                    blur_radius: 12.0 * h,
                },
                snap: true,
            }
        });
    iced::widget::mouse_area(card)
        .on_enter(Message::AnimHover { id: card_key.clone(), on: true })
        .on_exit(Message::AnimHover { id: card_key, on: false })
        .into()
}

fn glass_recent_row<'a>(app: &'a App, track_id: &str, index: usize) -> Element<'a, Message> {
    let t = app.tokens;
    let g = t.glass;
    let Some(track) = app.tracks.iter().find(|track| track.id == track_id) else {
        return space().width(0).into();
    };
    let is_current = app
        .current
        .as_ref()
        .map(|current| current.id == track_id)
        .unwrap_or(false);
    let playing = is_current && app.playback.is_playing;

    let left_marker: Element<'_, Message> = if is_current {
        row![
            container(space()).width(3).height(8).style(move |_| container::Style {
                background: Some(Background::Color(c(g.accent))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 2.0.into() },
                ..Default::default()
            }),
            container(space()).width(3).height(14).style(move |_| container::Style {
                background: Some(Background::Color(c(g.accent))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 2.0.into() },
                ..Default::default()
            }),
            container(space()).width(3).height(10).style(move |_| container::Style {
                background: Some(Background::Color(c(g.accent))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 2.0.into() },
                ..Default::default()
            }),
            container(space()).width(3).height(6).style(move |_| container::Style {
                background: Some(Background::Color(c(g.accent))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 2.0.into() },
                ..Default::default()
            }),
        ]
        .spacing(2)
        .height(14)
        .align_y(Alignment::End)
        .into()
    } else {
        iced::widget::text(format!("{:02}", index + 1))
            .size(11.0)
            .font(regular())
            .color(c(g.text_muted))
            .into()
    };
    let marker_box = container(left_marker)
        .width(28)
        .height(32)
        .center_x(Length::Fixed(28.0))
        .center_y(Length::Fixed(32.0))
        .style(|_| container::Style {
            background: None,
            border: Border::default(),
            shadow: Shadow::default(),
            ..Default::default()
        });

    let main = button(
        row![
            marker_box,
            track_art(app, track_id, t.s(2.5), true),
            column![
                iced::widget::text(track.title.clone())
                    .size(13.0)
                    .font(sans_weight(iced::font::Weight::Medium))
                    .color(c(g.text))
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
                .font(sans())
                .color(c(g.text_muted))
                .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(2)
            .width(Fill),
            iced::widget::text(format_duration(track.duration))
                .size(11.0)
                .font(regular())
                .color(c(g.text_muted)),
        ]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 })
    .on_press(Message::PlayTrack(track_id.to_string()))
    .style(move |_, _| button::Style {
        background: None,
        text_color: c(g.text),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    });

    let plus = add_to_playlist_button(app, track_id, true, true);
    let play_icon = if playing { icons::PAUSE_FILLED } else { icons::PLAY_FILLED };
    let play_btn = button(icon(play_icon, 14.0, c(if is_current { g.accent_contrast } else { g.text })))
        .width(28)
        .height(28)
        .padding(7)
        .on_press(Message::PlayPause)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(if is_current {
                    g.accent
                } else if hovered {
                    g.accent_soft
                } else {
                    g.row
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
                        c(g.border)
                    },
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: if is_current {
                    Shadow {
                        color: c(g.accent_glow),
                        offset: Vector::new(0.0, 0.0),
                        blur_radius: 14.0,
                    }
                } else {
                    Shadow::default()
                },
                snap: true,
            }
        });

    let row_content = container(
        row![container(main).width(Fill), plus, play_btn]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding(iced::Padding {
                top: t.s(0.5),
                right: t.s(0.75),
                bottom: t.s(0.5),
                left: t.s(0.75),
            })
            .width(Fill),
    )
    .width(Fill)
    .style(move |_| row_card_style(t, UiMode::Glass, is_current));

    let mut stack_col = column![with_context_menu(row_content.into(), track_id, ContextSource::Home, None)].spacing(0).width(Fill);
    if app.add_menu_track.as_deref() == Some(track_id) {
        stack_col = stack_col.push(add_to_playlist_panel(app, track_id));
    }
    stack_col.into()
}

fn glass_home(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let g = t.glass;

    // Hero spotlight
    let hero_text = column![
        row![
            iced::widget::text("AuroraMP")
                .size(t.s(1.875))
                .font(sans_weight(iced::font::Weight::Semibold))
                .color(c(g.text)),
            container(
                iced::widget::text("Liquid Glass")
                    .size(11.0)
                    .font(sans_weight(iced::font::Weight::Medium))
                    .color(c(g.text))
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
            }),
        ]
        .spacing(t.s(0.625))
        .align_y(Alignment::Center),
        iced::widget::text(
            "Modern desktop audio player with local library, streaming search, synchronized lyrics, and reactive visuals."
        )
        .size(11.0)
        .font(sans())
        .color(c(g.text_muted)),
        row![
            button(
                row![
                    icon(icons::SEARCH, 16.0, c(g.accent_contrast)),
                    iced::widget::text("Search YouTube")
                        .size(13.0)
                        .font(sans_weight(iced::font::Weight::Medium))
                        .color(c(g.accent_contrast)),
                ]
                .spacing(t.s(0.5))
                .align_y(Alignment::Center),
            )
            .padding(iced::Padding {
                top: t.s(0.55),
                right: t.s(1.0),
                bottom: t.s(0.55),
                left: t.s(1.0),
            })
            .on_press(Message::Route(Route::Search))
            .style(move |_, _| button::Style {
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
            }),
            button(
                row![
                    icon(icons::LIBRARY, 16.0, c(g.text)),
                    iced::widget::text("Open Library")
                        .size(13.0)
                        .font(sans_weight(iced::font::Weight::Medium))
                        .color(c(g.text)),
                ]
                .spacing(t.s(0.5))
                .align_y(Alignment::Center),
            )
            .padding(iced::Padding {
                top: t.s(0.55),
                right: t.s(1.0),
                bottom: t.s(0.55),
                left: t.s(1.0),
            })
            .on_press(Message::Route(Route::Library))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if hovered {
                        g.row_hover
                    } else {
                        g.row
                    }))),
                    text_color: c(g.text),
                    border: Border {
                        color: c(g.border_strong),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow {
                        color: c(g.highlight),
                        offset: Vector::new(0.0, 1.0),
                        blur_radius: 0.0,
                    },
                    snap: true,
                }
            }),
        ]
        .spacing(t.s(0.625))
        .padding(iced::Padding {
            top: t.s(0.5),
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .align_y(Alignment::Center),
    ]
    .spacing(t.s(0.5))
    .width(Fill);

    let wave = row(WAVE_BARS.into_iter().enumerate().map(|(i, h)| {
        let opacity = if app.playback.is_playing { 0.52 } else { 0.22 + (i % 3) as f32 * 0.10 };
        let color = g.text_bright.mix(g.accent, 0.55).with_alpha(opacity);
        container(space())
            .width(3)
            .height(h * 0.72)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(Background::Color(c(color))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            })
            .into()
    }))
    .spacing(t.s(0.375))
    .align_y(Alignment::Center)
    .height(128);

    let hero = container(
        row![
            container(hero_text).width(Fill).max_width(t.s(42.0)),
            wave,
        ]
        .spacing(t.s(1.0))
        .align_y(Alignment::Center),
    )
    .padding(t.s(1.5))
    .width(Fill)
    .style(move |_| panel_style(t, UiMode::Glass, true));

    let cards = row![
        quota_card(
            app,
            Route::Search,
            "search",
            "Search YouTube",
            "Stream and download audio".to_string()
        ),
        quota_card(
            app,
            Route::Library,
            "library",
            "Local Library",
            format!(
                "{} indexed track{}",
                app.tracks.len(),
                if app.tracks.len() == 1 { "" } else { "s" }
            )
        ),
        quota_card(
            app,
            Route::Playlists,
            "list-music",
            "Playlists",
            format!(
                "{} curated collection{}",
                app.playlists.len(),
                if app.playlists.len() == 1 { "" } else { "s" }
            )
        ),
        quota_card(
            app,
            Route::Settings,
            "settings",
            "Settings",
            "Themes, UI mode & RPC".to_string()
        ),
    ]
    .spacing(t.s(0.75))
    .width(Fill);

    // Recently added tracks
    let recent: Vec<&crate::backend::models::track::Track> = app
        .tracks
        .iter()
        .rev()
        .take(8)
        .collect();
    let needle = app.home_filter.trim().to_lowercase();
    let filtered: Vec<&crate::backend::models::track::Track> = recent
        .iter()
        .copied()
        .filter(|track| {
            needle.is_empty()
                || track.title.to_lowercase().contains(&needle)
                || track.author.to_lowercase().contains(&needle)
        })
        .collect();

    let filter_input = text_input("Filter title or artist...", &app.home_filter).id("aurora-home-filter")
        .on_input(Message::HomeFilterChanged)
        .padding(0)
        .size(12.0)
        .font(sans())
        .width(t.s(11.0))
        .style(move |_, status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border {
                    color: if focused { c(g.accent) } else { Color::TRANSPARENT },
                    width: 0.0,
                    radius: 0.0.into(),
                },
                icon: c(g.text_muted),
                placeholder: c(g.text_muted),
                value: c(g.text),
                selection: c(g.accent_soft),
            }
        });
    let filter_box = container(
        row![
            icon(icons::SEARCH, 14.0, c(g.text_muted)),
            filter_input,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding {
        top: 6.0,
        right: 12.0,
        bottom: 6.0,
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
    });

    let section_header = row![
        iced::widget::text("Recently Added Tracks")
            .size(15.0)
            .font(sans_weight(iced::font::Weight::Semibold))
            .color(c(g.text)),
        space().width(Fill),
        filter_box,
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let mut list = column(Vec::new()).spacing(t.s(0.375)).width(Fill);
    if filtered.is_empty() && recent.is_empty() {
        let empty = container(
            column![
                icon(icons::AUDIO_LINES, 24.0, c(g.accent)),
                iced::widget::text("No tracks in your library yet")
                    .size(13.0)
                    .font(sans_weight(iced::font::Weight::Medium))
                    .color(c(g.text)),
                iced::widget::text("Import MP3 files or search YouTube to add music.")
                    .size(11.0)
                    .font(sans())
                    .color(c(g.text_muted)),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .padding(iced::Padding {
            top: t.s(2.5),
            right: t.s(1.0),
            bottom: t.s(2.5),
            left: t.s(1.0),
        })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.row))),
            border: Border {
                color: c(g.border_strong),
                width: 1.0,
                radius: 16.0.into(),
            },
            ..Default::default()
        });
        list = list.push(empty);
    } else if filtered.is_empty() {
        let no_match: Element<'_, Message> = container(
            iced::widget::text(format!("No recent tracks matching “{}”.", app.home_filter))
                .size(12.0)
                .font(sans())
                .color(c(g.text_muted)),
        )
        .width(Fill)
        .center_x(Fill)
        .padding(iced::Padding {
            top: t.s(1.5),
            right: 0.0,
            bottom: t.s(1.5),
            left: 0.0,
        })
        .into();
        list = list.push(no_match);
    } else {
        for (idx, track) in filtered.iter().enumerate() {
            list = list.push(glass_recent_row(app, &track.id, idx));
        }
    }

    let recent_section = container(
        column![section_header, space().height(t.s(0.75)), list]
            .width(Fill),
    )
    .padding(t.s(1.25))
    .width(Fill)
    .style(move |_| panel_style(t, UiMode::Glass, false));

    column![hero, cards, recent_section]
        .spacing(t.s(1.0))
        .width(Fill)
        .into()
}

fn terminal_home(app: &App) -> Element<'_, Message> {
    let t = app.tokens;

    let header = container(
        column![
            row![
                iced::widget::text("AuroraMP")
                    .size(t.base())
                    .font(weight(iced::font::Weight::Bold))
                    .color(c(t.text_bright)),
                iced::widget::text(" // Audio Terminal")
                    .size(t.base())
                    .font(regular())
                    .color(c(t.border_bright)),
            ],
            iced::widget::text(
                "High-contrast command-line audio player. Query online streams, index local MP3s, curate playlist sets, and inspect synchronized lyrics."
            )
            .size(t.xs())
            .font(regular())
            .color(c(t.text_muted)),
        ]
        .spacing(t.s(0.375))
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, UiMode::Terminal, false));

    let cards_data = [
        (
            Route::Search,
            "01",
            "Search YouTube",
            "Query YouTube stream & download MP3s".to_string(),
            "STREAM",
        ),
        (
            Route::Library,
            "02",
            "Local Library",
            format!(
                "{} track{} registered in local database",
                app.tracks.len(),
                if app.tracks.len() == 1 { "" } else { "s" }
            ),
            "LIBRARY",
        ),
        (
            Route::Playlists,
            "03",
            "Playlists",
            format!(
                "{} curated collection{}",
                app.playlists.len(),
                if app.playlists.len() == 1 { "" } else { "s" }
            ),
            "PLAYLISTS",
        ),
        (
            Route::Settings,
            "04",
            "Settings",
            "Theme selector, Discord RPC daemon & audio engine".to_string(),
            "CONFIG",
        ),
    ];
    let cards = row(cards_data.into_iter().map(|(route, code, title, desc, tag)| {
        let body = column![
            row![
                iced::widget::text(code)
                    .size(t.xs())
                    .font(weight(iced::font::Weight::Bold))
                    .color(c(t.border_bright)),
                space().width(Fill),
                container(
                    iced::widget::text(tag)
                        .size(10.0)
                        .font(regular())
                        .color(c(t.text_dim))
                )
                .padding(iced::Padding { top: 2.0, right: 6.0, bottom: 2.0, left: 6.0 })
                .style(move |_| container::Style {
                    background: None,
                    border: Border { color: c(t.border), width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                }),
            ]
            .width(Fill)
            .align_y(Alignment::Center),
            iced::widget::text(title)
                .size(t.sm())
                .font(weight(iced::font::Weight::Semibold))
                .color(c(t.text_bright)),
            iced::widget::text(desc)
                .size(t.xs())
                .font(regular())
                .color(c(t.text_muted)),
        ]
        .spacing(t.s(0.5))
        .width(Fill);
        button(body)
            .width(Fill)
            .height(Fill)
            .padding(t.s(1.0))
            .on_press(Message::Route(route))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if hovered { t.hover } else { t.panel }))),
                    text_color: c(t.text),
                    border: Border {
                        color: c(if hovered { t.border_bright } else { t.border }),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .into()
    }))
    .spacing(t.s(0.75))
    .width(Fill)
    .height(Length::Fixed(t.s(9.0)));

    let mut col = column![header, cards].spacing(t.s(1.5)).width(Fill);
    let recent_all: Vec<&crate::backend::models::track::Track> = app.tracks.iter().rev().take(5).collect();
    let needle = app.home_filter.trim().to_lowercase();
    let recent: Vec<&crate::backend::models::track::Track> = recent_all
        .iter()
        .copied()
        .filter(|track| {
            needle.is_empty()
                || track.title.to_lowercase().contains(&needle)
                || track.author.to_lowercase().contains(&needle)
        })
        .collect();
    if !recent_all.is_empty() {
        let mut list_col = column(Vec::new()).spacing(t.s(0.25)).width(Fill);
        for (idx, track) in recent.iter().enumerate() {
            let is_current = app
                .current
                .as_ref()
                .map(|c| c.id == track.id)
                .unwrap_or(false);
            let is_playing = is_current && app.playback.is_playing;
            let idx_el: Element<'_, Message> = if is_current {
                row![
                    icon(if is_playing { icons::PLAY_FILLED } else { icons::PAUSE_FILLED }, 12.0, c(t.border_bright)),
                    iced::widget::text(format!("{:02}", idx + 1))
                        .size(t.xs())
                        .font(weight(iced::font::Weight::Semibold))
                        .color(c(t.border_bright)),
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
            } else {
                iced::widget::text(format!("{:02}", idx + 1))
                    .size(t.xs())
                    .font(weight(iced::font::Weight::Semibold))
                    .color(c(t.text_dim))
                    .into()
            };
            let play_label = if is_current && is_playing { "[ Pause ]" } else { "[ Play ]" };
            let play_btn = button(
                iced::widget::text(play_label)
                    .size(t.xs())
                    .font(regular())
                    .color(c(t.text)),
            )
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .on_press(Message::PlayPause)
            .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status));
            let row_content = container(
                row![
                    container(idx_el).width(t.s(2.0)),
                    track_art(app, &track.id, t.s(2.25), false),
                    column![
                        iced::widget::text(track.title.clone())
                            .size(t.xs())
                            .font(weight(iced::font::Weight::Semibold))
                            .color(c(t.text_bright))
                            .wrapping(iced::widget::text::Wrapping::None),
                        iced::widget::text(format!(
                            "{}{}",
                            track.author,
                            track.album.as_deref().map(|a| format!(" — {a}")).unwrap_or_default()
                        ))
                        .size(11.0)
                        .font(regular())
                        .color(c(t.text_muted))
                        .wrapping(iced::widget::text::Wrapping::None),
                    ]
                    .spacing(2)
                    .width(Fill),
                    iced::widget::text(format_duration(track.duration))
                        .size(11.0)
                        .font(regular())
                        .color(c(t.text_muted)),
                    add_to_playlist_button(app, &track.id, false, false),
                    play_btn,
                ]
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
                    text_color: Some(c(t.text)),
                    background: Some(Background::Color(c(if is_current { t.hover } else { t.panel }))),
                    border: Border {
                        color: c(if is_current { t.border_bright } else { t.border }),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }
            });
            list_col = list_col.push(with_context_menu(row_content.into(), &track.id, ContextSource::Home, None));
            if app.add_menu_track.as_deref() == Some(track.id.as_str()) {
                list_col = list_col.push(add_to_playlist_panel(app, &track.id));
            }
        }
        let filter_input = text_input("Filter title or artist...", &app.home_filter).id("aurora-home-filter")
            .on_input(Message::HomeFilterChanged)
            .padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .size(t.xs())
            .font(regular())
            .width(220)
            .style(input_style(t, UiMode::Terminal, false, true));
        let section_header = row![
            iced::widget::text("Recently Added Tracks")
                .size(t.sm())
                .font(weight(iced::font::Weight::Semibold))
                .color(c(t.text_bright)),
            iced::widget::text(format!("({} tracks)", recent.len()))
                .size(11.0)
                .font(regular())
                .color(c(t.text_muted)),
            space().width(Fill),
            iced::widget::text("Filter:")
                .size(t.xs())
                .font(regular())
                .color(c(t.text_muted)),
            filter_input,
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .width(Fill);
        let section = container(
            column![
                section_header,
                container(space())
                    .width(Fill)
                    .height(1)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(t.border))),
                        ..Default::default()
                    }),
                list_col,
            ]
            .spacing(t.s(0.625))
            .width(Fill),
        )
        .padding(t.s(1.0))
        .width(Fill)
        .style(move |_| panel_style(t, UiMode::Terminal, false));
        col = col.push(section);
    }
    col.into()
}
