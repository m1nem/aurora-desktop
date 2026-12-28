use iced::widget::canvas;
use iced::widget::{button, column, container, row, slider, space, stack};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, Message, format_time};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, logo_mark, regular, slider_style, txt,
    ui_regular, ui_weight,
};
use crate::ui::lyrics_view;
use crate::ui::visualizer::VisualizerProgram;

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let title = app
        .current
        .as_ref()
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "No track loaded".to_string());
    let author = app
        .current
        .as_ref()
        .map(|track| track.author.clone())
        .unwrap_or_else(|| "Choose a track in the library".to_string());

    let logo = logo_mark(
        t,
        20.0,
        if glass { g.text_muted } else { t.border_bright },
    );
    let heading = column![
        txt(
            if glass { "Now Playing" } else { "AuroraMP / Now Playing" },
            10.0,
            if glass { g.text_muted } else { t.text_muted },
            ui_regular(mode),
        ),
        txt(
            title.clone(),
            if glass { 14.0 } else { 14.0 },
            if glass { g.text_bright } else { t.text_bright },
            ui_weight(mode, iced::font::Weight::Semibold),
        ),
    ]
    .spacing(1)
    .width(Fill);

    let exit_button: Element<'_, Message> = if glass {
        button(
            row![
                icon(icons::X, 14.0, c(g.text_muted)),
                txt("Exit", 11.0, g.text_muted, ui_regular(mode)),
                container(txt("Esc", 9.0, g.text_muted, ui_regular(mode)))
                    .padding([2, 6])
                    .style(move |_| container::Style {
                        text_color: Some(c(g.text_muted)),
                        background: Some(Background::Color(c(g.input))),
                        border: Border {
                            color: c(g.border),
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .on_press(Message::CloseFullMode)
        .style(move |_, status| btn_style(t, mode, ButtonKind::Pill, status))
        .into()
    } else {
        button(txt(
            "[ EXIT FULLSCREEN · ESC ]",
            12.0,
            t.text_muted,
            regular(),
        ))
        .padding([4, 12])
        .on_press(Message::CloseFullMode)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: None,
                text_color: c(if hovered { t.text_bright } else { t.text_muted }),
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
    };

    let header_inner = row![
        row![logo, container(heading).width(Fill).clip(true)]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill),
        exit_button,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Fill);
    let header = if glass {
        container(header_inner)
            .width(Fill)
            .padding(iced::Padding {
                top: 10.0,
                right: 16.0,
                bottom: 10.0,
                left: 16.0,
            })
            .style(move |_| container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Color(c(g.surface))),
                border: Border {
                    color: c(g.border),
                    width: 1.0,
                    radius: 18.0.into(),
                },
                shadow: Shadow {
                    color: c(g.highlight),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 0.0,
                },
                snap: true,
            })
    } else {
        container(header_inner)
            .width(Fill)
            .padding([8, 16])
            .style(move |_| container::Style {
                text_color: Some(c(t.text)),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
    };

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        app.current.as_ref().map(|track| track.duration as f64).unwrap_or(0.0)
    };
    let max_seek = duration.max(1.0) as f32;
    let value = (app.playback.position as f32).clamp(0.0, max_seek);

    let art_size = 320.0_f32;
    let inner_art: Element<'_, Message> = match &app.cover {
        Some(handle) => iced::widget::image(handle.clone())
            .width(Length::Fixed(art_size))
            .height(Length::Fixed(art_size))
            .content_fit(ContentFit::Cover)
            .into(),
        None => container(icon(
            icons::MUSIC,
            art_size * 0.4,
            c(if glass { g.accent } else { t.text_muted }),
        ))
        .width(Length::Fixed(art_size))
        .height(Length::Fixed(art_size))
        .center_x(Length::Fixed(art_size))
        .center_y(Length::Fixed(art_size))
        .into(),
    };
    let artwork = container(inner_art)
        .width(Length::Fixed(art_size))
        .height(Length::Fixed(art_size))
        .clip(true)
        .style(move |_| {
            if glass {
                container::Style {
                    text_color: Some(c(g.text)),
                    background: Some(Background::Color(c(g.input))),
                    border: Border {
                        color: c(g.border_strong),
                        width: 1.0,
                        radius: 26.0.into(),
                    },
                    shadow: Shadow {
                        color: c(g.shadow),
                        offset: Vector::new(0.0, 24.0),
                        blur_radius: 60.0,
                    },
                    snap: true,
                }
            } else {
                container::Style {
                    text_color: Some(c(t.text)),
                    background: Some(Background::Color(c(t.input))),
                    border: Border {
                        color: c(t.border),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        });

    let transport_btn = |content: Element<'static, Message>, msg: Message| -> Element<'_, Message> {
        button(content)
            .padding(0)
            .on_press(msg)
            .style(move |_, status| {
                if glass {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                        text_color: c(if hovered { g.text } else { g.text_muted }),
                        border: Border {
                            color: c(if hovered { g.accent } else { g.border }),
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
                } else {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: None,
                        text_color: c(if hovered { t.text_bright } else { t.text_muted }),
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

    let prev: Element<'_, Message> = if glass {
        container(transport_btn(icon(icons::SKIP_BACK, 20.0, c(g.text_muted)), Message::Previous))
            .width(44)
            .height(44)
            .into()
    } else {
        transport_btn(
            txt("[ |<< ]", 12.0, t.text_muted, regular()),
            Message::Previous,
        )
    };
    let next: Element<'_, Message> = if glass {
        container(transport_btn(icon(icons::SKIP_FORWARD, 20.0, c(g.text_muted)), Message::Next))
            .width(44)
            .height(44)
            .into()
    } else {
        transport_btn(txt("[ >>| ]", 12.0, t.text_muted, regular()), Message::Next)
    };
    let play_pause: Element<'_, Message> = if glass {
        let play_icon = if app.playback.is_playing {
            icons::PAUSE_FILLED
        } else {
            icons::PLAY_FILLED
        };
        button(icon(play_icon, 22.0, c(g.accent_contrast)))
            .width(56)
            .height(56)
            .padding(0)
            .on_press(Message::PlayPause)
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
                    offset: Vector::new(0.0, 10.0),
                    blur_radius: 36.0,
                },
                snap: true,
            })
            .into()
    } else {
        button(txt(
            if app.playback.is_playing { "[ PAUSE ]" } else { "[ PLAY ]" },
            14.0,
            t.text_bright,
            ui_weight(mode, iced::font::Weight::Bold),
        ))
        .padding([6, 20])
        .on_press(Message::PlayPause)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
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
        })
        .into()
    };
    let transport = row![prev, play_pause, next]
        .spacing(12)
        .align_y(Alignment::Center);

    let time_color = if glass { g.text_muted } else { t.text_muted };
    let time_font = if glass { ui_regular(mode) } else { regular() };
    let seek_row = row![
        container(txt(format_time(app.playback.position), 11.0, time_color, time_font))
            .width(48)
            .align_x(Alignment::End),
        slider(0.0..=max_seek, value, Message::SeekChanged)
            .step(0.1_f32)
            .on_release(Message::SeekCommit)
            .style(slider_style(t, mode))
            .width(Fill),
        container(txt(
            if duration > 0.0 {
                format_time(duration)
            } else {
                "--:--".to_string()
            },
            11.0,
            time_color,
            time_font,
        ))
        .width(48),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    let volume_icon = if app.volume > 0.0 {
        icons::VOLUME_2
    } else {
        icons::VOLUME_X
    };
    let volume_pct = format!("{}%", (app.volume * 100.0).round() as u32);
    let volume_inner: Element<'_, Message> = if glass {
        row![
            button(icon(volume_icon, 16.0, c(g.text_muted)))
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
                }),
            slider(0.0..=1.0, app.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .style(slider_style(t, mode))
                .width(112),
            container(txt(volume_pct, 11.0, g.text_muted, ui_regular(mode)))
                .width(36)
                .align_x(Alignment::End),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            txt("VOL", 11.0, t.text_muted, regular()),
            slider(0.0..=1.0, app.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .style(slider_style(t, mode))
                .width(112),
            container(txt(volume_pct, 11.0, t.text_muted, regular()))
                .width(36)
                .align_x(Alignment::End),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    };
    let volume: Element<'_, Message> = if glass {
        container(volume_inner)
            .padding([8, 12])
            .style(move |_| container::Style {
                text_color: Some(c(g.text_muted)),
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
                snap: true,
            })
            .into()
    } else {
        container(volume_inner).padding([4, 0]).into()
    };

    let controls = container(
        column![transport, seek_row, volume]
            .spacing(8)
            .align_x(Alignment::Center)
            .width(Fill),
    )
    .max_width(576.0)
    .width(Fill);

    let mut stage_children: Vec<Element<'_, Message>> = Vec::new();
    stage_children.push(
        column![
            container(artwork).center_x(Fill),
            column![
                container(txt(
                    title,
                    20.0,
                    if glass { g.text_bright } else { t.text_bright },
                    ui_weight(mode, iced::font::Weight::Bold),
                ))
                .width(Fill)
                .clip(true),
                container(txt(
                    author,
                    14.0,
                    if glass { g.text_muted } else { t.text_muted },
                    ui_regular(mode),
                ))
                .width(Fill)
                .clip(true),
            ]
            .spacing(2)
            .align_x(Alignment::Center)
            .width(Fill)
            .max_width(576.0),
            controls,
        ]
        .spacing(16)
        .align_x(Alignment::Center)
        .width(Fill)
        .into(),
    );

    let stage = container(
        column(stage_children)
            .spacing(16)
            .align_x(Alignment::Center)
            .width(Fill),
    )
    .width(Fill)
    .height(Fill)
    .padding(16)
    .center_x(Fill)
    .center_y(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(if glass { g.text } else { t.text })),
        background: if glass {
            Some(Background::Color(c(g.surface_strong)))
        } else {
            None
        },
        border: Border {
            color: c(if glass { Rgba::rgba(0, 0, 0, 0.0) } else { t.border }),
            width: if glass { 0.0 } else { 1.0 },
            radius: if glass { 24.0.into() } else { 0.0.into() },
        },
        ..Default::default()
    });

    let lyrics_panel = container(lyrics_view::view(app))
        .width(Fill)
        .height(Fill)
        .padding(12);

    let main = container(
        row![
            container(stage).width(Fill),
            container(lyrics_panel).width(Fill),
        ]
        .spacing(0)
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .padding(0);

    let content = column![header, main]
        .spacing(0)
        .width(Fill)
        .height(Fill);

    let screen = container(content)
        .width(Fill)
        .height(Fill)
        .padding(if glass { 12.0 } else { 0.0 })
        .style(move |_| container::Style {
            text_color: Some(c(if glass { g.text } else { t.text })),
            background: Some(Background::Color(c(t.bg))),
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });

    // Layer the canvas over the stage artwork when visualization is enabled.
    let mut layers: Vec<Element<'_, Message>> = vec![screen.into()];
    if app.settings.visualization_enabled {
        let program = VisualizerProgram {
            reactivity: app.visualizer.reactivity.clone(),
            accent: c(if glass {
                g.accent
            } else {
                crate::theme::hex(&app.settings.player_customization.accent_color)
            }),
            artwork: crate::ui::visualizer::RectF {
                x: 165.0,
                y: 195.0,
                w: 320.0,
                h: 320.0,
            },
            controls: crate::ui::visualizer::RectF {
                x: 72.0,
                y: 606.0,
                w: 500.0,
                h: 100.0,
            },
            glass,
        };
        layers.push(
            container(canvas(program).width(Fill).height(Fill))
                .width(Fill)
                .height(Fill)
                .padding(iced::Padding {
                    top: if glass { 12.0 } else { 0.0 },
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .into(),
        );
    }
    stack(layers).into()
}

