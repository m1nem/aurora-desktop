use iced::widget::canvas::{LineCap, LineJoin, Path as CanvasPath, Stroke};
use iced::widget::{button, canvas, column, container, image, row, slider, space, stack};
use iced::{
    mouse, Alignment, Background, Border, Color, ContentFit, Element, Fill, FillPortion, Length,
    Point, Rectangle, Renderer, Shadow, Size, Theme, Vector,
};

use crate::icons;
use crate::state::{App, Message, format_time};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, logo_mark, regular, slider_style, txt, ui_regular, ui_weight,
};
use crate::ui::lyrics_view;
use crate::ui::visualizer::{RectF, VisualizerProgram, VisualizerReactivity};

const TITLEBAR_HEIGHT: f32 = 36.0;

struct StageGlowProgram {
    glow: Color,
    aurora: Color,
    glass: bool,
}

impl canvas::Program<Message> for StageGlowProgram {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if self.glass {
            let dim = 0.55_f32;
            let base = self.glow;
            let cx = bounds.width * 0.50;
            let cy = bounds.height * 0.45;
            let radius = bounds.width.min(bounds.height) * 0.68;
            for step in (0..36).rev() {
                let ratio = step as f32 / 35.0;
                let r = radius * ratio;
                let alpha = base.a * dim * 0.34 * (1.0 - ratio).powf(1.5) / 3.2;
                let color = Color { a: alpha, ..base };
                frame.fill(&canvas::Path::circle(Point::new(cx, cy), r.max(1.0)), color);
            }
            let second = self.aurora;
            let cx2 = bounds.width * 0.72;
            let cy2 = bounds.height * 0.22;
            let radius2 = bounds.width.min(bounds.height) * 0.42;
            for step in (0..24).rev() {
                let ratio = step as f32 / 23.0;
                let r = radius2 * ratio;
                let alpha = second.a * dim * 0.24 * (1.0 - ratio).powf(1.7) / 4.0;
                let color = Color { a: alpha, ..second };
                frame.fill(&canvas::Path::circle(Point::new(cx2, cy2), r.max(1.0)), color);
            }
        }
        vec![frame.into_geometry()]
    }
}

const COVER_OUTLINE_PAD: f32 = 18.0;
const COVER_RADIUS: f32 = 16.0;

struct CoverOutlineProgram {
    accent: Color,
    reactivity: VisualizerReactivity,
    cover_size: f32,
    pad: f32,
    glass: bool,
    animate: bool,
}

impl canvas::Program<Message> for CoverOutlineProgram {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return vec![frame.into_geometry()];
        }
        let reactive = &self.reactivity;
        let finite = |v: f32| if v.is_finite() { v.clamp(0.0, 1.3) } else { 0.0 };
        let pulse = finite(reactive.pulse).min(1.0);
        let bass = finite(reactive.bass).min(1.2);
        let beat = finite(reactive.beat_flash);
        let wobble = if reactive.wobble.is_finite() { reactive.wobble.abs() } else { 0.0 };
        let expansion = if self.animate {
            (bass * 2.0 + pulse * 3.2 + beat * 1.2 + wobble * pulse * 1.4).clamp(0.0, 5.0)
        } else {
            0.0
        };
        let base_gap = 6.5_f32;
        let max_gap = (self.pad - 5.0).max(base_gap);
        let gap = (base_gap + expansion).min(max_gap);
        let outline_w = self.cover_size + 2.0 * gap;
        let outline_h = self.cover_size + 2.0 * gap;
        let x = (bounds.width - outline_w) / 2.0;
        let y = (bounds.height - outline_h) / 2.0;
        let radius = COVER_RADIUS + gap;
        let path = CanvasPath::rounded_rectangle(
            Point::new(x, y),
            Size::new(outline_w, outline_h),
            radius.into(),
        );
        let dim = if self.glass { 0.78 } else { 1.0 };
        let line_width = 1.2 + bass * 0.8 + pulse * 0.8;
        let alpha = ((0.26 + bass * 0.18 + pulse * 0.22) * dim).min(0.72);
        if self.animate && (pulse > 0.03 || beat > 0.02) {
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color {
                        a: (alpha * 0.26).min(0.20),
                        ..self.accent
                    })
                    .with_width((line_width * 3.4).min(8.0))
                    .with_line_cap(LineCap::Round)
                    .with_line_join(LineJoin::Round),
            );
        }
        frame.stroke(
            &path,
            Stroke::default()
                .with_color(Color { a: alpha, ..self.accent })
                .with_width(line_width.max(1.0))
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );
        vec![frame.into_geometry()]
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let glass_effects = glass && app.settings.glass_effects;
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

    let window_w = app.window_size.width.max(820.0);
    let window_h = app.window_size.height.max(600.0);
    let overlay_h = (window_h - TITLEBAR_HEIGHT).max(400.0);
    let landscape = window_w >= window_h * 0.92;

    // Header content
    let logo = logo_mark(
        t,
        20.0,
        if glass { g.text_muted } else { t.border_bright },
    );
    let heading = column![
        txt(
            if glass { "Now Playing" } else { "AuroraMP / Now Playing" },
            if glass { 10.0 } else { 10.0 },
            if glass { g.text_muted } else { t.text_muted },
            ui_regular(mode),
        ),
        container(txt(
            title.clone(),
            14.0,
            if glass { g.text_bright } else { t.text_bright },
            ui_weight(mode, iced::font::Weight::Semibold),
        ))
        .width(Fill)
        .clip(true),
    ]
    .spacing(1)
    .width(Fill);

    let exit_button: Element<'_, Message> = if glass {
        let x_icon: Element<'_, Message> = icon(icons::X, 14.0, c(g.text_muted));
        let esc = container(txt("Esc", 9.0, g.text_muted, ui_regular(mode)))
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
            });
        button(
            row![
                x_icon,
                txt("Exit", 11.0, g.text_muted, ui_regular(mode)),
                esc,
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
        row![logo, heading]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill),
        exit_button,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Fill);

    let header: Element<'_, Message> = if glass {
        let top_rim = container(space())
            .width(Fill)
            .height(Length::Fixed(1.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(if glass_effects {
                    t.overlay_rim()
                } else {
                    g.highlight
                }))),
                ..Default::default()
            });
        let bottom_rim = container(space())
            .width(Fill)
            .height(Length::Fixed(1.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(if glass_effects {
                    if t.dark { t.glass.border } else { t.glass.border_strong }
                } else {
                    g.border
                }))),
                ..Default::default()
            });
        let header_content: Element<'_, Message> = column![
            top_rim,
            container(header_inner)
                .width(Fill)
                .padding(iced::Padding { top: 9.0, right: 16.0, bottom: 9.0, left: 16.0 })
                .style(move |_| container::Style {
                    text_color: Some(c(g.text)),
                    background: if glass_effects { None } else { Some(Background::Color(c(g.modal))) },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                }),
            bottom_rim,
        ]
        .width(Fill)
        .into();
        if glass_effects {
            let aura: Element<'_, Message> = match &app.cover {
                Some(cover) => image(cover.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(if t.dark { 0.78 } else { 0.50 })
                    .into(),
                None => image(app.aurora_backdrop.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(if t.dark { 0.88 } else { 0.72 })
                    .into(),
            };
            let tint: Element<'_, Message> = container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(
                        iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                            iced::gradient::ColorStop {
                                offset: 0.0,
                                color: c(t.overlay_tint_top().with_alpha(if t.dark { 0.62 } else { 0.78 })),
                            },
                            iced::gradient::ColorStop {
                                offset: 0.55,
                                color: c(t.overlay_tint_mid().with_alpha(if t.dark { 0.48 } else { 0.68 })),
                            },
                            iced::gradient::ColorStop {
                                offset: 1.0,
                                color: c(t.overlay_tint_bottom().with_alpha(if t.dark { 0.36 } else { 0.60 })),
                            },
                        ]),
                    ))),
                    ..Default::default()
                })
                .into();
            stack(vec![header_content])
                .width(Fill)
                .push_under(tint)
                .push_under(aura)
                .into()
        } else {
            header_content
        }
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
            .into()
    };

    let main_available_h = (overlay_h - if glass { 70.0 } else { 53.0 }).max(300.0);
    let stage_w = if landscape {
        (window_w * 0.45).max(320.0)
    } else {
        window_w
    };
    let stage_h = if landscape {
        main_available_h
    } else {
        (main_available_h * 0.56).max(240.0)
    };
    let stage_inner_w = (stage_w - 32.0).max(200.0);
    let stage_inner_h = (stage_h - 32.0).max(200.0);
    let target_art = (window_h * 0.48).min(t.s(28.0)).max(150.0);
    let art_size = target_art.min((stage_inner_h - 256.0 - 2.0 * COVER_OUTLINE_PAD).max(120.0));
    let cover_stack_size = art_size + 2.0 * COVER_OUTLINE_PAD;
    let controls_h = 132.0_f32;
    let title_block_h = 48.0_f32;
    let column_gap = 30.0_f32;
    let total_h = cover_stack_size + column_gap + title_block_h + column_gap + controls_h;
    let start_y = ((stage_inner_h - total_h) / 2.0).max(8.0);

    // Artwork
    let cover_handle = app
        .current
        .as_ref()
        .and_then(|track| app.thumbnails.get(&track.id));
    let inner_art: Element<'_, Message> = match cover_handle {
        Some(handle) => image(handle.clone())
            .width(Length::Fixed(art_size))
            .height(Length::Fixed(art_size))
            .content_fit(ContentFit::Cover)
            .border_radius(16)
            .into(),
        None => container(icon(
            icons::MUSIC,
            art_size * 0.34,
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
                    background: Some(Background::Color(c(g.surface_solid))),
                    border: Border {
                        color: c(g.border_strong),
                        width: 1.0,
                        radius: 16.0.into(),
                    },
                    shadow: Shadow {
                        color: c(g.accent_glow),
                        offset: Vector::new(0.0, 0.0),
                        blur_radius: 54.0,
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
                        radius: 16.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        });

    let cover_outline = canvas(CoverOutlineProgram {
        accent: c(if glass {
            g.accent
        } else {
            crate::theme::hex(&app.settings.player_customization.accent_color)
        }),
        reactivity: app.visualizer.reactivity.clone(),
        cover_size: art_size,
        pad: COVER_OUTLINE_PAD,
        glass,
        animate: app.settings.animations_enabled,
    })
    .width(Length::Fixed(cover_stack_size))
    .height(Length::Fixed(cover_stack_size));
    let cover_stack: Element<'_, Message> = stack(vec![
        container(space())
            .width(Length::Fixed(cover_stack_size))
            .height(Length::Fixed(cover_stack_size))
            .into(),
        cover_outline.into(),
        container(artwork)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .into(),
    ])
    .width(Length::Fixed(cover_stack_size))
    .height(Length::Fixed(cover_stack_size))
    .into();

    // Transport controls
    let glass_round_btn = |bytes: &'static [u8], icon_size: f32, button_size: f32, msg: Message| -> Element<'_, Message> {
        button(icon(bytes, icon_size, c(g.text_muted)))
            .width(button_size)
            .height(button_size)
            .padding((button_size - icon_size) / 2.0)
            .on_press(msg)
            .style(move |_, status| {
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
            })
            .into()
    };
    let terminal_btn = |label: &'static str, msg: Message| -> Element<'_, Message> {
        button(txt(label, 12.0, t.text_muted, regular()))
            .padding([5, 12])
            .on_press(msg)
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
    let prev = if glass {
        glass_round_btn(icons::SKIP_BACK, 20.0, 44.0, Message::Previous)
    } else {
        terminal_btn("[ |<< ]", Message::Previous)
    };
    let next = if glass {
        glass_round_btn(icons::SKIP_FORWARD, 20.0, 44.0, Message::Next)
    } else {
        terminal_btn("[ >>| ]", Message::Next)
    };
    let play_pause: Element<'_, Message> = if glass {
        let play_icon = if app.playback.is_playing {
            icons::PAUSE_FILLED
        } else {
            icons::PLAY_FILLED
        };
        button(icon(play_icon, 24.0, c(g.accent_contrast)))
            .width(56)
            .height(56)
            .padding(16)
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

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        app.current
            .as_ref()
            .map(|track| track.duration as f64)
            .unwrap_or(0.0)
    };
    let max_seek = duration.max(1.0) as f32;
    let value = (app.playback.position as f32).clamp(0.0, max_seek);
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

    let seek_row = iced::widget::mouse_area(seek_row).on_scroll(Message::TimelineScrolled);
    let volume = iced::widget::mouse_area(volume).on_scroll(Message::VolumeScrolled);
    let controls = container(
        column![transport, seek_row, volume]
            .spacing(8)
            .align_x(Alignment::Center)
            .width(Fill),
    )
    .max_width(576.0)
    .width(Fill);

    let title_block = column![
        container(txt(
            title,
            20.0,
            if glass { g.text_bright } else { t.text_bright },
            ui_weight(mode, iced::font::Weight::Bold),
        ))
        .width(Fill)
        .center_x(Fill)
        .clip(true),
        container(txt(
            author,
            14.0,
            if glass { g.text_muted } else { t.text_muted },
            ui_regular(mode),
        ))
        .width(Fill)
        .center_x(Fill)
        .clip(true),
    ]
    .spacing(2)
    .align_x(Alignment::Center)
    .width(Fill)
    .max_width(576.0);

    let stage_content: Element<'_, Message> = container(
        column![
            container(cover_stack).width(Fill).center_x(Fill),
            title_block,
            controls,
        ]
        .spacing(column_gap)
        .align_x(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .height(Fill)
    .center_y(Fill)
    .into();

    // Build the stage with embedded, clipped canvas behind controls.
    let mut stage_layers: Vec<Element<'_, Message>> = Vec::new();
    if glass_effects {
        let glow_program = StageGlowProgram {
            glow: c(g.accent_glow),
            aurora: c(g.aurora_2),
            glass,
        };
        stage_layers.push(canvas(glow_program).width(Fill).height(Fill).into());
    }
    if app.settings.visualization_enabled {
        let controls_y = start_y + cover_stack_size + column_gap + title_block_h + column_gap;
        let program = VisualizerProgram {
            reactivity: app.visualizer.reactivity.clone(),
            accent: c(if glass {
                g.accent
            } else {
                crate::theme::hex(&app.settings.player_customization.accent_color)
            }),
            artwork: RectF { x: 0.0, y: 0.0, w: 0.0, h: 0.0 },
            artwork_radius: 16.0,
            controls: RectF {
                x: 0.0,
                y: controls_y,
                w: stage_inner_w,
                h: controls_h,
            },
            glass,
        };
        stage_layers.push(canvas(program).width(Fill).height(Fill).into());
    }
    stage_layers.push(stage_content);

    let stage = container(stack(stage_layers))
        .width(Fill)
        .height(Fill)
        .padding(16)
        .clip(true)
        .style(move |_| {
            if glass {
                container::Style {
                    text_color: Some(c(g.text)),
                    background: None,
                    border: Border {
                        color: c(Rgba::rgba(0, 0, 0, 0.0)),
                        width: 0.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            } else {
                container::Style {
                    text_color: Some(c(t.text)),
                    background: None,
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

    let lyrics_layers: Vec<Element<'_, Message>> = if glass_effects {
        let glow = StageGlowProgram { glow: c(g.accent_glow), aurora: c(g.aurora_2), glass: true };
        vec![
            canvas(glow).width(Fill).height(Fill).into(),
            lyrics_view::view(app),
        ]
    } else {
        vec![lyrics_view::view(app)]
    };
    let lyrics_panel = container(stack(lyrics_layers))
        .width(Fill)
        .height(Fill)
        .padding(12)
        .clip(true)
        .style(move |_| container::Style {
            text_color: Some(c(g.text)),
            background: Some(Background::Color(c(t.bg))),
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });

    let main_inner: Element<'_, Message> = if landscape {
        row![
            container(stage).width(FillPortion(9)),
            container(lyrics_panel).width(FillPortion(11)),
        ]
        .spacing(0)
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        column![
            container(stage).height(FillPortion(11)),
            container(lyrics_panel).height(FillPortion(9)),
        ]
        .spacing(0)
        .width(Fill)
        .height(Fill)
        .into()
    };
    let main = container(main_inner)
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            text_color: Some(c(g.text)),
            background: if glass {
                Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(0.0).add_stops([
                        iced::gradient::ColorStop { offset: 0.0, color: c(if glass_effects { t.bg.mix(g.accent, if t.dark { 0.24 } else { 0.07 }) } else { t.bg }) },
                        iced::gradient::ColorStop { offset: 0.46, color: c(if glass_effects { t.bg.mix(g.accent, if t.dark { 0.12 } else { 0.04 }) } else { t.bg }) },
                        iced::gradient::ColorStop { offset: 0.62, color: c(t.bg) },
                        iced::gradient::ColorStop { offset: 1.0, color: c(t.bg) },
                    ]),
                )))
            } else {
                None
            },
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });

    let content = column![header, main]
        .width(Fill)
        .height(Fill);

    let mut bg_layers: Vec<Element<'_, Message>> = vec![
        container(space())
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.bg))),
                ..Default::default()
            })
            .into(),
    ];
    if glass_effects {
        bg_layers.push(
            image(app.aurora_backdrop.clone())
                .width(Fill)
                .height(Fill)
                .content_fit(ContentFit::Cover)
                .opacity(0.35_f32)
                .into(),
        );
        if let Some(cover) = &app.cover {
            bg_layers.push(
                image(cover.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(0.22_f32)
                    .into(),
            );
        }
    }
    bg_layers.push(content.into());
    let overlay = container(stack(bg_layers))
        .width(Fill)
        .height(Fill)
        .clip(true);

    container(overlay)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding { top: TITLEBAR_HEIGHT, right: 0.0, bottom: 0.0, left: 0.0 })
        .into()
}
