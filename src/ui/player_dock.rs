use iced::widget::{button, column, container, image, row, slider, space};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, FillPortion, Length, Shadow,
    Vector,
};

use crate::state::{App, Message, RepeatMode, format_time};
use crate::theme::{Tokens, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, regular, sans, sans_weight, slider_style, truncate, txt, weight,
};
use crate::icons;

fn cover<'a>(app: &App, t: Tokens, glass: bool, size: f32) -> Element<'a, Message> {
    let track_id = app.current.as_ref().map(|track| track.id.as_str());
    let handle = track_id.and_then(|id| app.thumbnails.get(id));
    let radius = 8.0_f32;
    let inner: Element<'a, Message> = if let Some(handle) = handle {
        image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        container(icon(
            icons::MUSIC,
            size * 0.5,
            c(if glass { t.glass.accent } else { t.text_muted }),
        ))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size))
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
                    radius: radius.into(),
                },
                shadow: Shadow {
                    color: c(t.glass.highlight),
                    offset: Vector::new(0.0, 1.0),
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

pub fn view(app: &App) -> Element<'_, Message> {
    match app.settings.ui_mode {
        UiMode::Glass => glass_dock(app),
        UiMode::Terminal => terminal_dock(app),
    }
}

fn glass_dock(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let g = t.glass;
    let cover_size = t.s(2.75); // h-11 w-11

    let title = app
        .current
        .as_ref()
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "No track loaded".to_string());
    let author = app
        .current
        .as_ref()
        .map(|track| track.author.clone())
        .unwrap_or_else(|| "Ready to play".to_string());

    let info = column![
        iced::widget::text(title)
            .size(13.0)
            .font(sans_weight(iced::font::Weight::Medium))
            .color(c(g.text))
            .wrapping(iced::widget::text::Wrapping::None),
        iced::widget::text(author)
            .size(11.0)
            .font(sans())
            .color(c(g.text_muted))
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(2)
    .width(Fill);

    let left = row![cover(app, t, true, cover_size), info]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill);

    let icon_btn = |bytes: &'static [u8], size: f32, active: bool, msg: Message| -> Element<'_, Message> {
        let color = if active { g.accent } else { g.text_muted };
        button(icon(bytes, size, c(color)))
            .width(30)
            .height(30)
            .padding((30.0 - size) / 2.0)
            .on_press(msg)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: if active || hovered {
                        Some(Background::Color(c(if active {
                            g.accent_soft
                        } else {
                            g.row_hover
                        })))
                    } else {
                        None
                    },
                    text_color: c(if active || hovered { g.text } else { g.text_muted }),
                    border: Border {
                        color: if active {
                            c(g.border_strong)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .into()
    };

    let play_icon = if app.playback.is_playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let play_hover = if app.settings.animations_enabled {
        app.anim_value("dock-play").clamp(0.0, 1.0)
    } else {
        0.0
    };
    let play_btn = button(icon(play_icon, 16.0, c(g.accent_contrast)))
        .width(38)
        .height(38)
        .padding(11)
        .on_press(Message::PlayPause)
        .style(move |_, status| {
            let h = if app.settings.animations_enabled {
                play_hover
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                1.0
            } else {
                0.0
            };
            let bg = g.accent.mix(crate::theme::Rgba::rgba(255, 255, 255, g.accent.a), 0.14 * h);
            button::Style {
                background: Some(Background::Color(c(bg))),
                text_color: c(g.accent_contrast),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow {
                    color: c(g.accent_glow).scale_alpha(0.65 + 0.35 * h),
                    offset: Vector::new(0.0, 6.0 + 2.0 * h),
                    blur_radius: 22.0 + 10.0 * h,
                },
                snap: true,
            }
        });
    let play_btn: Element<'_, Message> = iced::widget::mouse_area(play_btn)
        .on_enter(Message::AnimHover { id: "dock-play".to_string(), on: true })
        .on_exit(Message::AnimHover { id: "dock-play".to_string(), on: false })
        .into();

    let repeat_active = app.repeat != RepeatMode::Off;
    let transport = row![
        icon_btn(icons::SHUFFLE, 14.0, app.shuffle, Message::ToggleShuffle),
        icon_btn(icons::SKIP_BACK, 16.0, false, Message::Previous),
        play_btn,
        icon_btn(icons::SKIP_FORWARD, 16.0, false, Message::Next),
        icon_btn(icons::REPEAT, 14.0, repeat_active, Message::CycleRepeat),
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center);

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        app.current.as_ref().map(|t| t.duration as f64).unwrap_or(0.0)
    };
    let total_label = if duration > 0.0 {
        format_time(duration)
    } else {
        "--:--".to_string()
    };
    let max_seek = duration.max(1.0) as f32;
    let value = (app.playback.position as f32).clamp(0.0, max_seek);
    let seek = slider(0.0..=max_seek, value, Message::SeekChanged)
        .step(0.1_f32)
        .on_release(Message::SeekCommit)
        .style(slider_style(t, UiMode::Glass))
        .width(Fill);

    let progress = row![
        iced::widget::text(format_time(app.playback.position))
            .size(10.0)
            .font(regular())
            .color(c(g.text_muted)),
        seek,
        iced::widget::text(total_label)
            .size(10.0)
            .font(regular())
            .color(c(g.text_muted)),
    ]
    .spacing(t.s(0.625))
    .align_y(Alignment::Center)
    .width(Fill);

    let progress = iced::widget::mouse_area(progress).on_scroll(Message::TimelineScrolled);
    let center: Element<'_, Message> = container(
        column![transport, progress]
            .spacing(t.s(0.375))
            .align_x(Alignment::Center)
            .width(Fill),
    )
    .max_width(t.s(36.0))
    .width(Fill)
    .into();

    let has_track = app.current.is_some();
    let pill = |label: &'static str, icon_bytes: &'static [u8], msg: Message, enabled: bool| -> Element<'static, Message> {
        button(
            row![
                icon(icon_bytes, 14.0, c(g.text)),
                iced::widget::text(label)
                    .size(11.0)
                    .font(sans_weight(iced::font::Weight::Medium))
                    .color(c(g.text)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding(iced::Padding {
            top: t.s(0.25),
            right: t.s(0.55),
            bottom: t.s(0.25),
            left: t.s(0.55),
        })
        .on_press_maybe(if enabled { Some(msg) } else { None })
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(g.row))),
                text_color: c(if enabled { g.text } else { g.text_muted }),
                border: Border {
                    color: c(if hovered && enabled { g.accent } else { g.border }),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
    };

    let icon_pill = |icon_bytes: &'static [u8], msg: Message, enabled: bool| -> Element<'static, Message> {
        button(icon(icon_bytes, 14.0, c(if enabled { g.text } else { g.text_muted })))
            .width(32)
            .height(32)
            .padding(9)
            .on_press_maybe(if enabled { Some(msg) } else { None })
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if hovered && enabled { g.row_hover } else { g.row }))),
                    text_color: c(if enabled { g.text } else { g.text_muted }),
                    border: Border {
                        color: c(if hovered && enabled { g.border_strong } else { g.border }),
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
            })
            .into()
    };
    let lyrics_btn: Element<'_, Message> = if app.settings.plugins.lyrics_overlay {
        icon_pill(icons::MIC, Message::OpenLyrics, has_track)
    } else {
        space().width(0).into()
    };
    let full_btn: Element<'_, Message> = icon_pill(icons::MAXIMIZE_2, Message::OpenFullMode, has_track);

    let mute_icon = if app.volume > 0.0 {
        icons::VOLUME_2
    } else {
        icons::VOLUME_X
    };
    let volume_btn = button(icon(mute_icon, 14.0, c(g.text_muted)))
        .padding(0)
        .on_press(Message::VolumeChanged(if app.volume > 0.0 { 0.0 } else { 0.8 }))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: None,
                text_color: c(if hovered { g.text } else { g.text_muted }),
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            }
        });

    let volume_box = container(
        row![
            volume_btn,
            slider(0.0..=1.0, app.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .style(slider_style(t, UiMode::Glass))
                .width(if app.window_size.width < 1160.0 { 52.0 } else { 116.0 }),
            container(
                iced::widget::text(format!("{}%", (app.volume * 100.0).round() as u32))
                    .size(10.0)
                    .font(regular())
                    .color(c(g.text_muted)),
            )
            .width(if app.window_size.width < 1160.0 { 24.0 } else { 32.0 })
            .align_x(Alignment::End),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding {
        top: 6.0,
        right: if app.window_size.width < 1160.0 { 6.0 } else { 10.0 },
        bottom: 6.0,
        left: if app.window_size.width < 1160.0 { 5.0 } else { 8.0 },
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
    });

    let compact_dock = app.window_size.width < 1160.0;
    let volume_el: Element<'_, Message> = if compact_dock {
        space().width(0).into()
    } else {
        iced::widget::mouse_area(volume_box).on_scroll(Message::VolumeScrolled).into()
    };
    let liked = app.current.as_ref().map(|tr| app.is_track_liked(&tr.id)).unwrap_or(false);
    let queue_btn = icon_btn(icons::LIST_MUSIC, 14.0, app.queue_drawer_open, Message::ToggleQueueDrawer);
    let like_btn: Element<'_, Message> = if let Some(tr) = &app.current { icon_btn(icons::HEART, 14.0, liked, Message::ToggleLikeTrack(tr.id.clone())) } else { space().width(0).into() };
    let right = row![space().width(Fill), queue_btn, like_btn, lyrics_btn, full_btn, volume_el]
        .spacing(t.s(0.375))
        .align_y(Alignment::Center)
        .width(Fill);

    let inner_row = row![
        container(left).width(FillPortion(10)),
        container(center).width(FillPortion(13)),
        container(right).width(FillPortion(11)),
    ]
    .spacing(t.s(0.75))
    .align_y(Alignment::Center)
    .width(Fill);
    let inner = container(inner_row)
    .padding(iced::Padding {
        top: t.s(0.9),
        right: t.s(1.0),
        bottom: t.s(0.9),
        left: t.s(1.0),
    })
    .width(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(g.text)),
        background: Some(Background::Color(c(g.surface_strong))),
        border: Border {
            color: c(g.border),
            width: 1.0,
            radius: 28.0.into(),
        },
        shadow: Shadow {
            color: c(g.shadow),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        snap: true,
    });

    container(inner)
        .padding(iced::Padding {
            top: 0.0,
            right: t.s(1.25),
            bottom: t.s(0.85),
            left: t.s(1.0),
        })
        .width(Fill)
        .into()
}

fn terminal_dock(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let cover_size = t.s(2.25);

    let title = app
        .current
        .as_ref()
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "<! NO_TRACK_LOADED >".to_string());
    let author = app
        .current
        .as_ref()
        .map(|track| track.author.clone())
        .unwrap_or_else(|| "Ready to play".to_string());

    let info = column![
        iced::widget::text(title)
            .size(t.xs())
            .font(weight(iced::font::Weight::Semibold))
            .color(c(t.text_bright))
            .wrapping(iced::widget::text::Wrapping::None),
        iced::widget::text(author)
            .size(11.0)
            .font(crate::ui::common::regular())
            .color(c(t.text_muted))
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(2)
    .width(Fill);

    let left = row![cover(app, t, false, cover_size), info]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill);

    let bracket = |label: &'static str, active: bool, msg: Message| -> Element<'_, Message> {
        let text_color = if active {
            c(t.invert_text)
        } else {
            c(t.text_muted)
        };
        button(
            iced::widget::text(label)
                .size(t.xs())
                .font(if active {
                    weight(iced::font::Weight::Semibold)
                } else {
                    crate::ui::common::regular()
                })
                .color(text_color),
        )
        .padding(iced::Padding {
            top: 2.0,
            right: 8.0,
            bottom: 2.0,
            left: 8.0,
        })
        .on_press(msg)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            if active {
                button::Style {
                    background: Some(Background::Color(c(t.invert_bg))),
                    text_color: c(t.invert_text),
                    border: Border {
                        color: c(t.border_bright),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            } else {
                button::Style {
                    background: Some(Background::Color(c(if hovered { t.invert_bg } else { t.panel }))),
                    text_color: if hovered { c(t.invert_text) } else { c(t.text) },
                    border: Border {
                        color: c(if hovered { t.border_bright } else { t.border }),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        })
        .into()
    };

    let play_label = if app.playback.is_playing {
        "[ PAUSE ]"
    } else {
        "[ PLAY ]"
    };
    let repeat_label = match app.repeat {
        RepeatMode::Off => "[ REPEAT ]",
        RepeatMode::One => "[ REP: 1 ]",
        RepeatMode::All => "[ REP: ALL ]",
    };
    let play_btn = button(
        iced::widget::text(play_label)
            .size(t.xs())
            .font(weight(iced::font::Weight::Bold))
            .color(c(t.text_bright)),
    )
    .padding(iced::Padding {
        top: 2.0,
        right: t.s(0.875),
        bottom: 2.0,
        left: t.s(0.875),
    })
    .on_press(Message::PlayPause)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(c(if hovered { t.invert_bg } else { t.input }))),
            text_color: c(if hovered { t.invert_text } else { t.text_bright }),
            border: Border {
                color: c(t.border_bright),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    });

    let transport = row![
        bracket("[ SHUF ]", app.shuffle, Message::ToggleShuffle),
        bracket("[ |<< ]", false, Message::Previous),
        play_btn,
        bracket("[ >>| ]", false, Message::Next),
        bracket(repeat_label, app.repeat != RepeatMode::Off, Message::CycleRepeat),
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center);

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        app.current.as_ref().map(|t| t.duration as f64).unwrap_or(0.0)
    };
    let total_label = if duration > 0.0 {
        format_time(duration)
    } else {
        "--:--".to_string()
    };
    let max_seek = duration.max(1.0) as f32;
    let value = (app.playback.position as f32).clamp(0.0, max_seek);
    let pct = if duration > 0.0 {
        (app.playback.position / duration * 100.0).clamp(0.0, 100.0).round() as u32
    } else {
        0
    };
    let seek = slider(0.0..=max_seek, value, Message::SeekChanged)
        .step(0.1_f32)
        .on_release(Message::SeekCommit)
        .style(slider_style(t, UiMode::Terminal))
        .width(Fill);

    let progress = row![
        iced::widget::text(format!(
            "{} / {}",
            format_time(app.playback.position),
            total_label
        ))
        .size(11.0)
        .font(crate::ui::common::regular())
        .color(c(t.text_muted)),
        seek,
        iced::widget::text(format!("{pct}%"))
            .size(10.0)
            .font(crate::ui::common::regular())
            .color(c(t.text_dim)),
    ]
    .spacing(t.s(0.625))
    .align_y(Alignment::Center)
    .width(Fill);

    let progress = iced::widget::mouse_area(progress).on_scroll(Message::TimelineScrolled);
    let center = column![transport, progress]
        .spacing(t.s(0.375))
        .align_x(Alignment::Center)
        .width(Fill)
        .max_width(t.s(36.0));

    let has_track = app.current.is_some();
    let term_btn = |label: &'static str, msg: Message, enabled: bool| -> Element<'static, Message> {
        button(
            iced::widget::text(label)
                .size(t.xs())
                .font(crate::ui::common::regular())
                .color(c(if enabled { t.text_muted } else { t.text_dim }))
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .padding(iced::Padding {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        })
        .on_press_maybe(if enabled { Some(msg) } else { None })
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: None,
                text_color: c(if hovered && enabled { t.text_bright } else { t.text_muted }),
                border: Border {
                    color: c(if hovered && enabled { t.border_bright } else { t.border }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
    };

    let full_btn = term_btn("[ FULL ]", Message::OpenFullMode, has_track);
    let lyrics_btn = if app.settings.plugins.lyrics_overlay {
        term_btn("[ LYRICS ]", Message::OpenLyrics, has_track)
    } else {
        Element::from(space().width(0))
    };

    let vol_label = if app.volume > 0.0 { "VOL" } else { "MUTE" };
    let mute_btn = button(
        iced::widget::text(vol_label)
            .size(t.xs())
            .font(crate::ui::common::regular())
            .color(c(t.text_muted)),
    )
    .padding(0)
    .width(t.s(2.0))
    .on_press(Message::VolumeChanged(if app.volume > 0.0 { 0.0 } else { 0.8 }))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: None,
            text_color: c(if hovered { t.text_bright } else { t.text_muted }),
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        }
    });

    let volume_box = container(
        row![
            mute_btn,
            slider(0.0..=1.0, app.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .style(slider_style(t, UiMode::Terminal))
                .width(82),
            container(
                iced::widget::text(format!("{}%", (app.volume * 100.0).round() as u32))
                    .size(10.0)
                    .font(regular())
                    .color(c(t.text_muted)),
            )
            .width(30)
            .align_x(Alignment::End),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(170.0))
    .padding(iced::Padding {
        top: t.s(0.25),
        right: 14.0,
        bottom: t.s(0.25),
        left: 8.0,
    })
    .style(move |_| container::Style {
        background: Some(Background::Color(c(t.input))),
        border: Border {
            color: c(t.border),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let term_liked = app.current.as_ref().map(|tr| app.is_track_liked(&tr.id)).unwrap_or(false);
    let term_queue = term_btn("[ Q ]", Message::ToggleQueueDrawer, true);
    let term_like: Element<'static, Message> = if let Some(tr) = app.current.clone() { term_btn(if term_liked { "[ ♥ ]" } else { "[ ♡ ]" }, Message::ToggleLikeTrack(tr.id), true) } else { space().width(0).into() };
    let volume_box = iced::widget::mouse_area(volume_box).on_scroll(Message::VolumeScrolled);
    let right = row![space().width(Fill), term_queue, term_like, full_btn, lyrics_btn, volume_box]
        .spacing(t.s(0.375))
        .align_y(Alignment::Center)
        .width(Fill);

    let inner = row![
        container(left).width(FillPortion(10)),
        container(center).width(FillPortion(15)),
        container(right).width(FillPortion(10)),
    ]
    .spacing(t.s(0.625))
    .align_y(Alignment::Center)
    .padding(iced::Padding {
        top: 8.0,
        right: 16.0,
        bottom: 8.0,
        left: 12.0,
    })
    .width(Fill);

    container(inner)
        .width(Fill)
        .style(move |_| container::Style {
            text_color: Some(c(t.text)),
            background: Some(Background::Color(c(t.panel))),
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}
