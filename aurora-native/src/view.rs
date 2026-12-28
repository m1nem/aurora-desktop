use iced::widget::image::Handle as ImageHandle;
use iced::widget::svg::Handle as SvgHandle;
use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, slider, space, svg, text,
    text_input,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Font, Theme,
};

use crate::icons;
use crate::state::{
    APP_VERSION, App, Message, RepeatMode, Route, format_time,
};
use crate::theme::{Palette, ThemeId, UiMode};

const FONT_NAME: &str = "JetBrainsMonoNL Nerd Font";

fn font() -> Font {
    Font::with_name(FONT_NAME)
}

fn pad(top: f32, right: f32, bottom: f32, left: f32) -> iced::Padding {
    iced::Padding { top, right, bottom, left }
}

fn icon(bytes: &'static [u8], size: f32, color: Color) -> Element<'static, Message> {
    svg(SvgHandle::from_memory(bytes))
        .width(size)
        .height(size)
        .style(move |_: &Theme, _| svg::Style { color: Some(color) })
        .into()
}

fn logo(size: f32) -> Element<'static, Message> {
    svg(SvgHandle::from_memory(icons::LOGO_SVG))
        .width(size)
        .height(size)
        .into()
}

fn card_style(pal: Palette, mode: UiMode, elevation: u8, bright: bool) -> container::Style {
    container::Style {
        text_color: Some(pal.text),
        background: Some(pal.surface(mode, elevation)),
        border: pal.border(mode, bright),
        shadow: pal.shadow(mode),
        snap: true,
    }
}

fn flat_style(background: Option<Background>, border_color: Option<Color>) -> container::Style {
    container::Style {
        background,
        border: Border {
            color: border_color.unwrap_or(Color::TRANSPARENT),
            width: if border_color.is_some() { 1.0 } else { 0.0 },
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn button_style(
    pal: Palette,
    mode: UiMode,
    active: bool,
    status: button::Status,
) -> button::Style {
    let radius: f32 = pal.card_radius(mode).min(10.0);
    let (background, border_color) = match status {
        button::Status::Active => {
            if active {
                (
                    Some(Background::Color(pal.alpha(pal.accent, 0.20))),
                    Some(pal.alpha(pal.accent, 0.9)),
                )
            } else {
                (None, None)
            }
        }
        button::Status::Hovered => (
            Some(Background::Color(pal.alpha(pal.hover, 0.92))),
            Some(pal.alpha(pal.border, 0.9)),
        ),
        button::Status::Pressed => (
            Some(Background::Color(pal.alpha(pal.accent, 0.28))),
            Some(pal.accent),
        ),
        button::Status::Disabled => (None, None),
    };
    button::Style {
        background,
        text_color: if active { pal.accent } else { pal.text },
        border: Border {
            color: border_color.unwrap_or(Color::TRANSPARENT),
            width: if border_color.is_some() { 1.0 } else { 0.0 },
            radius: radius.into(),
        },
        shadow: Default::default(),
        snap: true,
    }
}

fn icon_button<'a>(
    bytes: &'static [u8],
    size: f32,
    color: Color,
    active: bool,
    msg: Option<Message>,
    pal: Palette,
    mode: UiMode,
) -> Element<'a, Message> {
    button(icon(bytes, size, color))
        .padding(7)
        .on_press_maybe(msg)
        .style(move |_, status| button_style(pal, mode, active, status))
        .into()
}

fn text_input_style(pal: Palette, mode: UiMode) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let focused = matches!(
            status,
            text_input::Status::Focused { .. } | text_input::Status::Hovered
        );
        text_input::Style {
            background: Background::Color(pal.input),
            border: Border {
                color: if focused { pal.accent } else { pal.border },
                width: 1.0,
                radius: pal.card_radius(mode).min(8.0).into(),
            },
            icon: pal.muted,
            placeholder: pal.dim,
            value: pal.text,
            selection: pal.alpha(pal.accent, 0.45),
        }
    }
}

fn slider_style(pal: Palette) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_, _| slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(pal.accent), Background::Color(pal.hover)),
            width: 4.0,
            border: Border::default(),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.0 },
            background: Background::Color(pal.accent),
            border_width: 0.0,
            border_color: pal.accent,
        },
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let pal = app.palette();
    let mode = app.prefs.ui_mode;

    let mut layers: Vec<Element<'_, Message>> = Vec::new();

    let base_bg = match mode {
        UiMode::Glass => pal.alpha(pal.bg, 0.90),
        UiMode::Terminal => pal.bg,
    };
    layers.push(
        container(space())
            .width(Fill)
            .height(Fill)
            .style(move |_| flat_style(Some(Background::Color(base_bg)), None))
            .into(),
    );

    if mode == UiMode::Glass {
        if let Some(handle) = &app.cover {
            layers.push(
                image(handle.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(0.42_f32)
                    .into(),
            );
        }
    }

    let shell = column![
        title_bar(app, pal, mode),
        row![sidebar(app, pal, mode), content(app, pal, mode)]
            .height(Fill)
            .width(Fill),
        player_dock(app, pal, mode),
    ]
    .width(Fill)
    .height(Fill);

    layers.push(shell.into());

    container(iced::widget::stack(layers))
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.bg)),
            border: Border {
                color: pal.alpha(pal.border, 0.9),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn title_bar(app: &App, pal: Palette, mode: UiMode) -> Element<'_, Message> {
    let drag = mouse_area(
        row![
            logo(22.0),
            text("AURORA MP")
                .size(13)
                .font(font())
                .color(pal.text_bright),
            text(format!("// v{} native", APP_VERSION))
                .size(11)
                .font(font())
                .color(pal.dim),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .on_press(Message::WindowDrag);

    let drag_region = container(drag)
        .padding([0, 12])
        .width(Fill)
        .height(Fill)
        .align_y(Alignment::Center);

    let mode_icon = match mode {
        UiMode::Glass => icons::glass(),
        UiMode::Terminal => icons::terminal(),
    };
    let mode_label = match mode {
        UiMode::Glass => "GLASS",
        UiMode::Terminal => "TERMINAL",
    };

    let controls = row![
        button(
            row![
                icon(mode_icon, 14.0, pal.accent),
                text(mode_label).size(11).font(font()).color(pal.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([5, 9])
        .on_press(Message::ToggleMode)
        .style(move |_, status| button_style(pal, mode, false, status)),
        button(
            row![
                icon(icons::palette(), 14.0, pal.accent),
                text(app.prefs.theme.label())
                    .size(11)
                    .font(font())
                    .color(pal.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([5, 9])
        .on_press(Message::CycleTheme)
        .style(move |_, status| button_style(pal, mode, false, status)),
        space().width(8),
        icon_button(
            icons::minimize(),
            15.0,
            pal.muted,
            false,
            Some(Message::WindowMinimize),
            pal,
            mode,
        ),
        icon_button(
            icons::maximize(),
            14.0,
            pal.muted,
            false,
            Some(Message::WindowToggleMaximize),
            pal,
            mode,
        ),
        icon_button(
            icons::close(),
            15.0,
            pal.danger,
            false,
            Some(Message::WindowClose),
            pal,
            mode,
        ),
    ]
    .spacing(4)
    .padding([0, 8])
    .align_y(Alignment::Center);

    container(row![drag_region, controls].height(Fill).width(Fill))
        .width(Fill)
        .height(42)
        .style(move |_| {
            flat_style(
                Some(Background::Color(match mode {
                    UiMode::Glass => pal.alpha(pal.panel, 0.78),
                    UiMode::Terminal => pal.panel,
                })),
                Some(pal.border),
            )
        })
        .into()
}

fn sidebar(app: &App, pal: Palette, mode: UiMode) -> Element<'_, Message> {
    let nav = column(
        Route::ALL
            .into_iter()
            .map(|route| {
                let active = app.route == route;
                let (icon_bytes, color) = match route {
                    Route::Home => (icons::home(), if active { pal.accent } else { pal.muted }),
                    Route::Search => (icons::search(), if active { pal.accent } else { pal.muted }),
                    Route::Library => (
                        icons::library(),
                        if active { pal.accent } else { pal.muted },
                    ),
                    Route::Playlists => (
                        icons::playlists(),
                        if active { pal.accent } else { pal.muted },
                    ),
                    Route::Settings => (
                        icons::settings(),
                        if active { pal.accent } else { pal.muted },
                    ),
                };
                button(
                    row![icon(icon_bytes, 16.0, color), text(route.label()).size(13).font(font())]
                        .spacing(10)
                        .align_y(Alignment::Center),
                )
                .width(Fill)
                .padding([9, 12])
                .on_press(Message::Route(route))
                .style(move |_, status| button_style(pal, mode, active, status))
                .into()
            })
            .collect::<Vec<Element<'_, Message>>>(),
    )
    .spacing(4);

    let theme_dots = row(ThemeId::ALL.into_iter().map(|theme| {
        let selected = app.prefs.theme == theme;
        let swatch_pal = Palette::resolve(theme, mode);
        button(space())
            .width(18)
            .height(18)
            .padding(0)
            .on_press(Message::SetTheme(theme))
            .style(move |_, status| {
                let hovered = !matches!(status, button::Status::Active);
                button::Style {
                    background: Some(Background::Color(swatch_pal.accent)),
                    text_color: pal.text,
                    border: Border {
                        color: if selected || hovered {
                            pal.text_bright
                        } else {
                            pal.border
                        },
                        width: if selected { 2.0 } else { 1.0 },
                        radius: 5.0.into(),
                    },
                    shadow: Default::default(),
                    snap: true,
                }
            })
            .into()
    }))
    .spacing(6);

    let logo_block = row![
        logo(34.0),
        column![
            text("AuroraMP")
                .size(16)
                .font(font())
                .color(pal.text_bright),
            text("NATIVE RUST")
                .size(10)
                .font(font())
                .color(pal.dim),
        ]
        .spacing(1),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    container(
        column![
            logo_block,
            space().height(16),
            nav,
            space().height(Fill),
            column![
                text("THEME").size(10).font(font()).color(pal.dim),
                theme_dots,
                space().height(8),
                row![
                    button(
                        row![
                            icon(
                                if app.prefs.ui_mode == UiMode::Glass {
                                    icons::glass()
                                } else {
                                    icons::terminal()
                                },
                                13.0,
                                pal.accent,
                            ),
                            text(match app.prefs.ui_mode {
                                UiMode::Glass => "Glass",
                                UiMode::Terminal => "Terminal",
                            })
                            .size(11)
                            .font(font())
                            .color(pal.text),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 8])
                    .on_press(Message::ToggleMode)
                    .style(move |_, status| button_style(pal, mode, false, status)),
                ],
                text(format!("v{} // native port", APP_VERSION))
                    .size(10)
                    .font(font())
                    .color(pal.dim),
                text("Inspired by Tauri v1.6.0")
                    .size(10)
                    .font(font())
                    .color(pal.dim),
            ]
            .spacing(6),
        ]
        .height(Fill)
        .width(Fill)
        .padding(14),
    )
    .width(224)
    .height(Fill)
    .padding(pad(12.0, 8.0, 12.0, 12.0))
    .style(move |_| container::Style {
        background: None,
        ..Default::default()
    })
    .into()
}

fn content(app: &App, pal: Palette, mode: UiMode) -> Element<'_, Message> {
    let inner: Element<'_, Message> = match app.route {
        Route::Library => library_view(app, pal, mode),
        Route::Home => home_view(app, pal, mode),
        Route::Search => stub_view(
            "SEARCH",
            "YouTube Music search and native downloader arrive in Phase 5.",
            pal,
            mode,
        ),
        Route::Playlists => stub_view(
            "PLAYLISTS",
            "Playlists, Exportify CSV import, and queue management arrive in Phase 3.",
            pal,
            mode,
        ),
        Route::Settings => stub_view(
            "SETTINGS",
            "Auth, Jam, Discord RPC, digital output, and plugin settings arrive in later phases.",
            pal,
            mode,
        ),
    };
    container(inner)
        .padding(pad(12.0, 12.0, 12.0, 4.0))
        .width(Fill)
        .height(Fill)
        .into()
}

fn page_card<'a>(
    header: &'a str,
    subtitle: String,
    body: Element<'a, Message>,
    pal: Palette,
    mode: UiMode,
) -> Element<'a, Message> {
    container(
        column![
            row![
                text(header).size(18).font(font()).color(pal.text_bright),
                space().width(Fill),
                text(subtitle).size(11).font(font()).color(pal.muted),
            ]
            .align_y(Alignment::Center),
            space().height(10),
            body,
        ]
        .height(Fill)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .height(Fill)
    .style(move |_| card_style(pal, mode, 1, false))
    .into()
}

fn library_view(app: &App, pal: Palette, mode: UiMode) -> Element<'_, Message> {
    let visible = app.visible_tracks();
    let subtitle = if app.scanning {
        "Scanning...".to_string()
    } else {
        format!(
            "{} shown / {} total",
            visible.len(),
            app.tracks.len()
        )
    };

    let filter = text_input("Filter tracks, artists, albums...", &app.filter)
        .on_input(Message::FilterChanged)
        .padding(10)
        .font(font())
        .size(13)
        .style(text_input_style(pal, mode));

    let scan_input = text_input("Music folder to scan (defaults to ~/Music + app media)", &app.prefs.scan_dir)
        .on_input(Message::ScanDirChanged)
        .on_submit(Message::ScanRequested)
        .padding(10)
        .font(font())
        .size(12)
        .style(text_input_style(pal, mode));

    let scan_button = button(
        row![
            icon(icons::refresh(), 14.0, pal.invert_text),
            text(if app.scanning { "SCANNING..." } else { "SCAN" })
                .size(11)
                .font(font())
                .color(if app.scanning { pal.muted } else { pal.invert_text }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .on_press_maybe(if app.scanning {
        None
    } else {
        Some(Message::ScanRequested)
    })
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                pal.alpha(pal.accent, 0.85)
            } else {
                pal.accent
            })),
            text_color: pal.invert_text,
            border: Border {
                color: pal.accent,
                width: 1.0,
                radius: pal.card_radius(mode).min(8.0).into(),
            },
            shadow: Default::default(),
            snap: true,
        }
    });

    let toolbar = row![filter.width(Fill), scan_input.width(Fill), scan_button]
        .spacing(8)
        .align_y(Alignment::Center);

    let list_content: Element<'_, Message> = if visible.is_empty() {
        container(
            column![
                icon(icons::music(), 38.0, pal.dim),
                text(if app.scanning {
                    "Scanning your music folders..."
                } else {
                    "No tracks yet"
                })
                .size(15)
                .font(font())
                .color(pal.text),
                text("Set a music folder above and press Scan to populate the library.")
                    .size(12)
                    .font(font())
                    .color(pal.muted),
            ]
            .spacing(10)
            .align_x(Alignment::Center),
        )
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .into()
    } else {
        let mut list = column(Vec::new()).spacing(4).width(Fill);
        for track in visible {
            let is_current = app
                .current
                .as_ref()
                .map(|current| current.id == track.id)
                .unwrap_or(false);
            let is_playing = is_current && app.playback.is_playing;
            let title_color = if is_current { pal.accent } else { pal.text };
            let marker = if is_playing {
                icon(icons::play(), 13.0, pal.accent)
            } else {
                icon(icons::music(), 13.0, pal.dim)
            };
            let item = button(
                row![
                    marker,
                    column![
                        text(track.title.clone())
                            .size(13)
                            .font(font())
                            .color(title_color),
                        text(format!(
                            "{}{}",
                            track.author,
                            track
                                .album
                                .as_deref()
                                .map(|album| format!("  //  {album}"))
                                .unwrap_or_default()
                        ))
                        .size(11)
                        .font(font())
                        .color(pal.muted),
                    ]
                    .spacing(1)
                    .width(Fill),
                    text(format_time(track.duration as f64))
                        .size(11)
                        .font(font())
                        .color(pal.muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([8, 10])
            .on_press(Message::PlayTrack(track.id.clone()))
            .style(move |_, status| button_style(pal, mode, is_current, status));
            list = list.push(item);
        }
        scrollable(list)
            .height(Fill)
            .width(Fill)
            .into()
    };

    let body = column![
        toolbar,
        if let Some(status) = &app.status {
            text(status).size(11).font(font()).color(pal.muted)
        } else {
            text("").size(11)
        },
        space().height(4),
        container(list_content).height(Fill).width(Fill),
    ]
    .spacing(8)
    .height(Fill)
    .width(Fill);

    page_card("LIBRARY", subtitle, body.into(), pal, mode)
}

fn home_view(app: &App, pal: Palette, mode: UiMode) -> Element<'_, Message> {
    let now_playing = app
        .current
        .as_ref()
        .map(|track| format!("{} — {}", track.title, track.author))
        .unwrap_or_else(|| "Nothing playing".to_string());
    let duration_total: u64 = app.tracks.iter().map(|track| track.duration).sum();
    let body = column![
        container(
            column![
                text("NOW PLAYING").size(11).font(font()).color(pal.dim),
                text(now_playing).size(16).font(font()).color(pal.text_bright),
                text(format!(
                    "{} / {}",
                    format_time(app.playback.position),
                    format_time(app.playback.duration)
                ))
                .size(12)
                .font(font())
                .color(pal.muted),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Fill)
        .style(move |_| card_style(pal, mode, 0, false)),
        row![
            stat_card("TRACKS", app.tracks.len().to_string(), pal, mode),
            stat_card(
                "RUNTIME",
                format_time(duration_total as f64),
                pal,
                mode,
            ),
            stat_card(
                "UI MODE",
                match app.prefs.ui_mode {
                    UiMode::Glass => "GLASS".to_string(),
                    UiMode::Terminal => "TERMINAL".to_string(),
                },
                pal,
                mode,
            ),
            stat_card(
                "THEME",
                app.prefs.theme.label().to_string(),
                pal,
                mode,
            ),
        ]
        .spacing(12),
        text("Pure Rust native rewrite // iced + wgpu rendering, rodio audio engine, SQLite library")
            .size(11)
            .font(font())
            .color(pal.muted),
    ]
    .spacing(14)
    .width(Fill);

    page_card("HOME", format!("v{} native", APP_VERSION), body.into(), pal, mode)
}

fn stat_card<'a>(
    label: &'a str,
    value: String,
    pal: Palette,
    mode: UiMode,
) -> Element<'a, Message> {
    container(
        column![
            text(label).size(10).font(font()).color(pal.dim),
            text(value).size(15).font(font()).color(pal.accent),
        ]
        .spacing(4),
    )
    .padding(14)
    .width(Fill)
    .style(move |_| card_style(pal, mode, 0, false))
    .into()
}

fn stub_view<'a>(
    title: &'a str,
    message: &'a str,
    pal: Palette,
    mode: UiMode,
) -> Element<'a, Message> {
    let body = container(
        column![
            icon(icons::playlists(), 36.0, pal.accent),
            text(message).size(13).font(font()).color(pal.text),
            text("Native route stub — feature parity pending in later phases.")
                .size(11)
                .font(font())
                .color(pal.dim),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .center_x(Fill)
    .center_y(Fill);
    page_card(title, "pending".to_string(), body.into(), pal, mode)
}

fn player_dock(app: &App, pal: Palette, mode: UiMode) -> Element<'_, Message> {
    let art: Element<'_, Message> = match (&app.cover, mode) {
        (Some(handle), UiMode::Glass) => image(handle.clone())
            .width(58)
            .height(58)
            .content_fit(ContentFit::Cover)
            .into(),
        _ => container(logo(38.0))
            .width(58)
            .height(58)
            .center_x(Fill)
            .center_y(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.alpha(pal.accent, 0.12))),
                border: Border {
                    color: pal.alpha(pal.border, 0.9),
                    width: 1.0,
                    radius: pal.card_radius(mode).min(10.0).into(),
                },
                ..Default::default()
            })
            .into(),
    };

    let (title, author, duration) = match &app.current {
        Some(track) => (
            track.title.clone(),
            track.author.clone(),
            if app.playback.duration > 0.0 {
                app.playback.duration
            } else {
                track.duration as f64
            },
        ),
        None => ("Nothing playing".to_string(), "Select a track".to_string(), 0.0),
    };

    let info = column![
        text(title)
            .size(13)
            .font(font())
            .color(pal.text_bright),
        text(author).size(11).font(font()).color(pal.muted),
    ]
    .spacing(3)
    .width(220);

    let play_icon = if app.playback.is_playing {
        icons::pause()
    } else {
        icons::play()
    };
    let transport = row![
        icon_button(
            icons::shuffle(),
            15.0,
            if app.shuffle { pal.accent } else { pal.muted },
            app.shuffle,
            Some(Message::ToggleShuffle),
            pal,
            mode,
        ),
        icon_button(
            icons::prev(),
            17.0,
            pal.text,
            false,
            Some(Message::Previous),
            pal,
            mode,
        ),
        button(icon(play_icon, 18.0, pal.invert_text))
            .padding([9, 12])
            .on_press(Message::PlayPause)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hovered {
                        pal.alpha(pal.accent, 0.85)
                    } else {
                        pal.accent
                    })),
                    text_color: pal.invert_text,
                    border: Border {
                        color: pal.accent,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Default::default(),
                    snap: true,
                }
            }),
        icon_button(
            icons::next(),
            17.0,
            pal.text,
            false,
            Some(Message::Next),
            pal,
            mode,
        ),
        icon_button(
            if app.repeat == RepeatMode::One {
                icons::repeat_one()
            } else {
                icons::repeat()
            },
            15.0,
            if app.repeat == RepeatMode::Off {
                pal.muted
            } else {
                pal.accent
            },
            app.repeat != RepeatMode::Off,
            Some(Message::CycleRepeat),
            pal,
            mode,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let repeat_label = match app.repeat {
        RepeatMode::Off => "REPEAT OFF",
        RepeatMode::All => "REPEAT ALL",
        RepeatMode::One => "REPEAT ONE",
    };
    let max_seek = duration.max(1.0) as f32;
    let seek_value = (app.playback.position as f32).clamp(0.0, max_seek);
    let seek = slider(0.0..=max_seek, seek_value, Message::SeekChanged)
        .on_release(Message::SeekCommit)
        .step(0.5_f32)
        .style(slider_style(pal))
        .width(Fill);
    let progress = column![
        row![
            text(format_time(app.playback.position))
                .size(10)
                .font(font())
                .color(pal.muted),
            space().width(Fill),
            text(format!("{}  //  {}", repeat_label, if app.shuffle { "SHUFFLE ON" } else { "SHUFFLE OFF" }))
                .size(10)
                .font(font())
                .color(pal.dim),
            space().width(Fill),
            text(format_time(duration))
                .size(10)
                .font(font())
                .color(pal.muted),
        ]
        .align_y(Alignment::Center),
        seek,
    ]
    .spacing(2)
    .width(Fill);

    let volume_icon = if app.volume <= 0.001 {
        icons::mute()
    } else {
        icons::volume()
    };
    let volume = row![
        icon(volume_icon, 16.0, pal.muted),
        slider(0.0..=1.0, app.volume, Message::VolumeChanged)
            .step(0.01_f32)
            .style(slider_style(pal))
            .width(92),
        text(format!("{:>3}%", (app.volume * 100.0).round() as u32))
            .size(10)
            .font(font())
            .color(pal.muted),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        row![
            art,
            info,
            space().width(12),
            column![transport, progress]
                .spacing(4)
                .width(Fill)
                .align_x(Alignment::Center),
            space().width(12),
            volume,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding([10, 14])
        .height(Fill)
        .width(Fill),
    )
    .padding(pad(0.0, 12.0, 12.0, 12.0))
    .height(98)
    .width(Fill)
    .style(move |_| {
        let mut style = card_style(pal, mode, 2, false);
        style.border.radius = pal.card_radius(mode).into();
        style
    })
    .into()
}

#[allow(dead_code)]
fn _keep_image_handle_type(_: ImageHandle) {}
