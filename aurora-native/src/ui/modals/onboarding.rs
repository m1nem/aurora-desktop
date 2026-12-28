use iced::widget::{button, column, container, row, scrollable, space};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::settings::EQUALIZER_PRESETS;
use crate::state::{App, ImportKind, Message, OnboardingState, Route};
use crate::theme::{ThemeId, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, chunk_rows, glass_toggle, icon, logo_tile, panel_style, regular, scroll_style, terminal_toggle, ui_regular, ui_weight, weight,
};

const STEPS: [&str; 7] = [
    "Welcome",
    "Audio output",
    "Equalizer",
    "Appearance",
    "Lyrics display",
    "Music library",
    "Ready",
];

pub fn view<'a>(app: &'a App, state: &'a OnboardingState) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let step = state.step.min(6);

    let panel_width = if glass { 760.0 } else { t.s(48.0) };

    let header = if glass {
        container(
            row![
                column![
                    iced::widget::text("First-Launch Setup")
                        .size(11.0)
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                        .color(c(g.text_muted)),
                    iced::widget::text(STEPS[step])
                        .size(t.lg())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(g.text)),
                ]
                .spacing(2)
                .width(Fill),
                close_button(app, true),
            ]
            .spacing(t.s(1.0))
            .align_y(Alignment::Start)
            .width(Fill),
        )
        .padding(iced::Padding {
            top: t.s(1.1),
            right: t.s(1.75),
            bottom: t.s(1.1),
            left: t.s(1.75),
        })
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: c(g.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
    } else {
        container(
            row![
                column![
                    iced::widget::text("AURORA_MP / FIRST-LAUNCH SETUP")
                        .size(10.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(t.text_dim)),
                    iced::widget::text(STEPS[step])
                        .size(t.base())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(t.text_bright)),
                ]
                .spacing(4)
                .width(Fill),
                small_terminal_button(app, "[ CLOSE ]", Message::CloseOnboarding, ButtonKind::Pill),
            ]
            .spacing(t.s(1.0))
            .align_y(Alignment::Start)
            .width(Fill),
        )
        .padding(t.s(1.25))
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
    };

    let stepper: Element<'_, Message> = if glass {
        let mut dots: Vec<Element<'_, Message>> = Vec::new();
        for (idx, _) in STEPS.iter().enumerate() {
            let (w, color) = if idx == step {
                (22.0, g.accent)
            } else if idx < step {
                (7.0, g.accent)
            } else {
                (7.0, g.border_strong)
            };
            let color = color.with_alpha(if idx < step { 0.65 } else { 1.0 });
            dots.push(
                container(space())
                    .width(w)
                    .height(7)
                    .style(move |_: &iced::Theme| container::Style {
                        background: Some(Background::Color(c(color))),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 999.0.into(),
                        },
                        shadow: if idx == step {
                            Shadow {
                                color: c(g.accent_glow),
                                offset: Vector::new(0.0, 0.0),
                                blur_radius: 12.0,
                            }
                        } else {
                            Shadow::default()
                        },
                        ..Default::default()
                    })
                    .into(),
            );
        }
        let stepper = container(
            row![
                row(dots).spacing(6).align_y(Alignment::Center),
                space().width(Fill),
                iced::widget::text(format!("{} / {}", step + 1, STEPS.len()))
                    .size(11.0)
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                    .color(c(g.text)),
                iced::widget::text(" · ")
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(g.text_muted)),
                iced::widget::text(STEPS[step])
                    .size(11.0)
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                    .color(c(g.text)),
            ]
            .align_y(Alignment::Center)
            .padding(iced::Padding {
                top: t.s(0.55),
                right: t.s(0.85),
                bottom: t.s(0.55),
                left: t.s(0.85),
            })
            .width(Fill),
        )
        .width(Fill)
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
        container(stepper)
            .padding(iced::Padding {
                top: t.s(1.0),
                right: t.s(1.75),
                bottom: 0.0,
                left: t.s(1.75),
            })
            .width(Fill)
            .into()
    } else {
        let mut cells: Vec<Element<'_, Message>> = Vec::new();
        for (idx, label) in STEPS.iter().enumerate() {
            let border_color = if idx == step {
                t.border_bright
            } else {
                t.border
            };
            let text_color = if idx == step {
                t.text_bright
            } else if idx < step {
                t.text_muted
            } else {
                t.text_dim
            };
            cells.push(
                container(
                    iced::widget::text(format!("{}. {}", idx + 1, label))
                        .size(10.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(text_color)),
                )
                .padding(iced::Padding { top: 6.0, right: 8.0, bottom: 6.0, left: 8.0 })
                .width(Fill)
                .center_x(Fill)
                .style(move |_| container::Style {
                    border: Border {
                        color: c(border_color),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                })
                .into(),
            );
        }
        row(cells).spacing(4).width(Fill).into()
    };

    let body: Element<'_, Message> = match step {
        0 => welcome_step(app),
        1 => audio_step(app),
        2 => equalizer_step(app),
        3 => appearance_step(app),
        4 => lyrics_step(app),
        5 => library_step(app),
        _ => ready_step(app),
    };

    let body_container = container(body)
        .padding(iced::Padding {
            top: if glass { t.s(1.5) } else { t.s(1.0) },
            right: if glass { t.s(1.75) } else { t.s(1.25) },
            bottom: if glass { t.s(1.5) } else { t.s(1.25) },
            left: if glass { t.s(1.75) } else { t.s(1.25) },
        })
        .width(Fill)
        .max_height(520.0);

    let footer = if glass {
        container(
            row![
                if step > 0 {
                    Element::from(pill_button(
                        app,
                        "← Back",
                        Message::OnboardingBack,
                        false,
                    ))
                } else {
                    Element::from(space().width(0))
                },
                if step < 6 {
                    Element::from(
                        button(
                            iced::widget::text("Skip setup")
                                .size(12.0)
                                .font(ui_regular(app.settings.ui_mode))
                                .color(c(g.text_muted)),
                        )
                        .padding(iced::Padding { top: 6.0, right: 8.0, bottom: 6.0, left: 8.0 })
                        .on_press(Message::OnboardingSkip)
                        .style(|_, _| button::Style {
                            background: None,
                            text_color: Color::WHITE,
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        }),
                    )
                } else {
                    Element::from(space().width(0))
                },
                space().width(Fill),
                if step < 6 {
                    pill_button(app, "Continue →", Message::OnboardingNext, true)
                } else {
                    pill_button(app, "✓ Finish", Message::OnboardingFinish, true)
                },
            ]
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .padding(iced::Padding {
                top: t.s(1.0),
                right: t.s(1.75),
                bottom: t.s(1.0),
                left: t.s(1.75),
            })
            .width(Fill),
        )
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: c(g.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
    } else {
        container(
            row![
                if step > 0 {
                    Element::from(small_terminal_button(app, "[ Back ]", Message::OnboardingBack, ButtonKind::Subtle))
                } else {
                    Element::from(space().width(0))
                },
                if step < 6 {
                    Element::from(small_terminal_button(app, "[ Skip setup ]", Message::OnboardingSkip, ButtonKind::Ghost))
                } else {
                    Element::from(space().width(0))
                },
                space().width(Fill),
                if step < 6 {
                    small_terminal_button(app, "[ Continue ]", Message::OnboardingNext, ButtonKind::Primary)
                } else {
                    small_terminal_button(app, "[ Finish ]", Message::OnboardingFinish, ButtonKind::Primary)
                },
            ]
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .padding(t.s(1.25))
            .width(Fill),
        )
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
    };

    let panel_col = column![
        header,
        stepper,
        container(scrollable(body_container).style(scroll_style(t, mode))).max_height(520.0),
        footer
    ]
        .width(Length::Fixed(panel_width));
    let panel = container(panel_col)
        .width(Length::Fixed(panel_width))
        .max_height(760.0)
        .style(move |_| {
            if glass {
                container::Style {
                    text_color: Some(c(g.text)),
                    background: Some(Background::Color(c(g.modal))),
                    border: Border {
                        color: c(g.modal_border),
                        width: 1.0,
                        radius: 20.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba8(0, 0, 0, 0.4),
                        offset: Vector::new(0.0, 18.0),
                        blur_radius: 44.0,
                    },
                    snap: true,
                }
            } else {
                container::Style {
                    text_color: Some(c(t.text)),
                    background: Some(Background::Color(c(t.panel))),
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

    container(panel)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .padding(24)
        .style(move |_| container::Style {
            background: Some(Background::Color(if glass {
                c(g.scrim)
            } else {
                Color::from_rgba8(0, 0, 0, 0.75)
            })),
            ..Default::default()
        })
        .into()
}

fn close_button<'a>(app: &'a App, glass: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let g = t.glass;
    let content: Element<'a, Message> = if glass {
        icon(icons::X, 16.0, c(g.text_muted))
    } else {
        iced::widget::text("[ CLOSE ]")
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(t.text_muted))
            .into()
    };
    let mut b = button(content).on_press(Message::CloseOnboarding);
    if glass {
        return b.width(34).height(34).padding(0).style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(g.row))),
                text_color: c(g.text_muted),
                border: Border {
                    color: c(if hovered { g.border_strong } else { g.border }),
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
        }).into()
    } else {
        b.padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status))
            .into()
    }
}

fn pill_button<'a>(app: &'a App, label: &'a str, msg: Message, primary: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let g = t.glass;
    button(
        iced::widget::text(label)
            .size(13.0)
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
            .color(c(if primary { g.accent_contrast } else { g.text })),
    )
    .padding(iced::Padding {
        top: t.s(0.55),
        right: t.s(1.0),
        bottom: t.s(0.55),
        left: t.s(1.0),
    })
    .on_press(msg)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if primary {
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
                background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                text_color: c(g.text),
                border: Border {
                    color: c(g.border_strong),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    })
    .into()
}

fn small_terminal_button<'a>(
    app: &'a App,
    label: &'a str,
    msg: Message,
    kind: ButtonKind,
) -> Element<'a, Message> {
    let t = app.tokens;
    button(
        iced::widget::text(label)
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
            .color(c(if kind == ButtonKind::Primary {
                t.text_bright
            } else {
                t.text_muted
            })),
    )
    .padding(iced::Padding {
        top: t.s(0.375),
        right: t.s(0.75),
        bottom: t.s(0.375),
        left: t.s(0.75),
    })
    .on_press(msg)
    .style(move |_, status| btn_style(t, UiMode::Terminal, kind, status))
    .into()
}

fn paragraph<'a>(app: &'a App, text: &'a str) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    iced::widget::text(text)
        .size(if glass { t.sm() } else { t.xs() })
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { t.glass.text_muted } else { t.text_muted }))
        .into()
}

fn welcome_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    if glass {
        column![
            container(logo_tile(64.0))
                .center_x(Fill)
                .width(Fill),
            paragraph(
                app,
                "Welcome to Aurora. Set up a few playback and appearance preferences now, or skip and change them later in Settings."
            ),
            paragraph(
                app,
                "Nothing is changed until you make a selection. You can close this setup at any time and return to it from Settings."
            ),
        ]
        .spacing(t.s(1.0))
        .align_x(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        column![
            logo_tile(40.0),
            paragraph(
                app,
                "Welcome to Aurora. Set up a few playback and appearance preferences now, or skip and change them later in Settings."
            ),
            paragraph(
                app,
                "Nothing is changed until you make a selection. You can close this setup at any time and return to it from Settings."
            ),
        ]
        .spacing(t.s(0.75))
        .width(Fill)
        .into()
    }
}

fn audio_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;

    let mut options: Vec<Element<'_, Message>> = vec![step_option(
        app,
        "System Default",
        app.settings.audio_output_device_id.is_none(),
        Message::SelectAudioDevice("__default__".to_string()),
    )];
    if let Some(output) = &app.audio_output {
        for device in &output.devices {
            let label = format!(
                "{}{}{}",
                device.name,
                if device.is_default { " (System Default)" } else { "" },
                if device.is_available { "" } else { " (Unavailable)" }
            );
            options.push(step_option(
                app,
                &label,
                app.settings.audio_output_device_id.as_deref() == Some(device.id.as_str()),
                Message::SelectAudioDevice(device.id.clone()),
            ));
        }
    }
    let rows = chunk_rows(options, 2, t.s(0.5), false);
    let active_label = app
        .audio_output
        .as_ref()
        .and_then(|o| o.active_device_name.clone())
        .map(|n| format!("Active output: {n}"))
        .unwrap_or_else(|| {
            if app.audio_output_busy {
                "Active output: Checking audio devices…".to_string()
            } else {
                "Active output: Default system device".to_string()
            }
        });
    let mut body: Vec<Element<'_, Message>> = vec![
        paragraph(
            app,
            "Choose the output used by Aurora's native audio engine. The saved preference is restored at startup; if a device is unavailable, Aurora falls back while retaining your choice.",
        )
        .into(),
    ];
    body.extend(rows);
    body.push(
        row![
            if glass {
                Element::from(
                    container(
                        iced::widget::text(active_label)
                            .size(11.0)
                            .font(ui_regular(app.settings.ui_mode))
                            .color(c(g.text_muted)),
                    )
                    .padding(iced::Padding { top: 4.0, right: 10.0, bottom: 4.0, left: 10.0 })
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(g.row))),
                        border: Border { color: c(g.border), width: 1.0, radius: 999.0.into() },
                        ..Default::default()
                    }),
                )
            } else {
                Element::from(
                    iced::widget::text(active_label)
                        .size(10.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(t.text_dim)),
                )
            },
            space().width(Fill),
            if glass {
                pill_button(app, "↻ Refresh", Message::RefreshAudioDevices, false)
            } else {
                small_terminal_button(app, if app.audio_output_busy { "[ Checking... ]" } else { "[ Refresh ]" }, Message::RefreshAudioDevices, ButtonKind::Subtle)
            },
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .width(Fill)
        .into(),
    );
    if let Some(error) = &app.audio_output_error {
        body.push(
            container(
                iced::widget::text(error.clone())
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(Color::from_rgb8(252, 165, 165)),
            )
            .padding(8.0)
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(if glass {
                    Color::from_rgba8(239, 68, 68, 0.10)
                } else {
                    c(t.panel)
                })),
                border: Border { color: Color::from_rgb8(153, 27, 27), width: 1.0, radius: if glass { 12.0.into() } else { 0.0.into() } },
                ..Default::default()
            })
            .into(),
        );
    }
    column(body).spacing(t.s(0.75)).width(Fill).into()
}

fn equalizer_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let mut options: Vec<Element<'_, Message>> = Vec::new();
    for (id, name, _) in EQUALIZER_PRESETS {
        options.push(step_option(
            app,
            name,
            app.settings.equalizer_preset == id,
            Message::SetEqualizerPreset(id.to_string()),
        ));
    }
    let rows = chunk_rows(options, 3, t.s(0.5), false);
    let mut body: Vec<Element<'_, Message>> = vec![
        paragraph(
            app,
            "Choose a profile for the existing native 10-band equalizer. Selecting a profile enables the equalizer; you can tune individual bands later from Settings.",
        )
        .into(),
    ];
    body.extend(rows);
    body.push(
        paragraph(
            app,
            "Presets immediately update the native 10-band DSP. Moving any band switches the active profile to Custom.",
        )
        .into(),
    );
    let _ = glass;
    column(body).spacing(t.s(0.75)).width(Fill).into()
}

fn appearance_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let mut themes: Vec<Element<'_, Message>> = Vec::new();
    for theme in ThemeId::ALL {
        let preset = theme.preset();
        let selected = app.settings.theme == theme;
        themes.push(step_option(
            app,
            &format!("{} — {}", preset.name, preset.description),
            selected,
            Message::SetTheme(theme),
        ));
    }
    let rows = chunk_rows(themes, 2, t.s(0.75), false);
    let mut body: Vec<Element<'_, Message>> = vec![
        paragraph(
            app,
            "Select an existing Aurora theme and choose between Aurora's custom title bar or the operating system's native title bar.",
        )
        .into(),
        iced::widget::text("Color theme")
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text } else { t.text_bright }))
            .into(),
    ];
    body.extend(rows);
    body.push(
        row![
            step_option(
                app,
                "Liquid Glass",
                app.settings.ui_mode == UiMode::Glass,
                Message::SetUiMode(UiMode::Glass)
            ),
            step_option(
                app,
                "Audio Terminal (Classic)",
                app.settings.ui_mode == UiMode::Terminal,
                Message::SetUiMode(UiMode::Terminal)
            ),
        ]
        .spacing(t.s(0.75))
        .width(Fill)
        .into(),
    );
    body.push(
        row![
            step_option(
                app,
                "Custom Aurora title bar",
                app.settings.title_bar_mode == "custom",
                Message::SetTitleBarMode("custom".to_string())
            ),
            step_option(
                app,
                "Native system title bar",
                app.settings.title_bar_mode == "native",
                Message::SetTitleBarMode("native".to_string())
            ),
        ]
        .spacing(t.s(0.75))
        .width(Fill)
        .into(),
    );
    column(body).spacing(t.s(0.75)).width(Fill).into()
}

fn lyrics_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    column![
        paragraph(
            app,
            "Lyrics language / display. Romanized lyrics are used only when Aurora can identify the language and produce a reliable local reading; otherwise the original lyrics remain visible.",
        ),
        row![
            step_option(
                app,
                "Original lyrics",
                app.settings.lyrics_display_mode == "original",
                Message::SetLyricsMode("original".to_string())
            ),
            step_option(
                app,
                "Romanized when supported",
                app.settings.lyrics_display_mode == "romanized",
                Message::SetLyricsMode("romanized".to_string())
            ),
        ]
        .spacing(t.s(0.75))
        .width(Fill),
    ]
    .spacing(t.s(0.75))
    .width(Fill)
    .into()
}

fn library_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let info: Element<'_, Message> = if glass {
        container(
            iced::widget::text(
                "Folder selection imports the files once; Aurora does not watch the original folder for future changes.",
            )
            .size(12.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(g.text_muted)),
        )
        .padding(iced::Padding { top: 12.0, right: 14.0, bottom: 12.0, left: 14.0 })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.accent_soft))),
            border: Border { color: c(g.border), width: 1.0, radius: 14.0.into() },
            ..Default::default()
        })
        .into()
    } else {
        container(
            iced::widget::text(
                "Folder selection imports the files once; Aurora does not watch the original folder for future changes.",
            )
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(t.text_dim)),
        )
        .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 12.0 })
        .style(move |_| container::Style {
            border: Border { color: c(t.border_bright), width: 2.0, radius: 0.0.into() },
            ..Default::default()
        })
        .into()
    };
    let count = if glass {
        Element::from(
            container(
                iced::widget::text(format!(
                    "{} {} in library",
                    app.tracks.len(),
                    if app.tracks.len() == 1 { "track" } else { "tracks" }
                ))
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text_muted)),
            )
            .padding(iced::Padding { top: 4.0, right: 10.0, bottom: 4.0, left: 10.0 })
            .style(move |_| container::Style {
                background: Some(Background::Color(c(g.row))),
                border: Border { color: c(g.border), width: 1.0, radius: 999.0.into() },
                ..Default::default()
            }),
        )
    } else {
        Element::from(space().width(0))
    };
    column![
        paragraph(
            app,
            "Import audio files or a folder of audio files into your library now, or skip this step and import later from the Library."
        ),
        info,
        row![
            if glass {
                pill_button(app, "Import MP3", Message::ImportRequested(ImportKind::Files), false)
            } else {
                small_terminal_button(app, "[ + Import MP3 ]", Message::ImportRequested(ImportKind::Files), ButtonKind::Subtle)
            },
            if glass {
                pill_button(app, "Import Folder", Message::ImportRequested(ImportKind::Folder), false)
            } else {
                small_terminal_button(app, "[ + Folder ]", Message::ImportRequested(ImportKind::Folder), ButtonKind::Subtle)
            },
            count,
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .width(Fill),
    ]
    .spacing(t.s(0.75))
    .width(Fill)
    .into()
}

fn ready_step(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let theme_name = app.settings.theme.name();
    let output = app
        .audio_output
        .as_ref()
        .and_then(|o| o.active_device_name.clone())
        .unwrap_or_else(|| "Default system device".to_string());
    let eq = format!(
        "{} · {}",
        app.settings.selected_preset_name(),
        if app.settings.equalizer_enabled {
            "Enabled"
        } else {
            "Bypassed"
        }
    );
    let summaries = [
        (
            "UI Style",
            match app.settings.ui_mode {
                UiMode::Glass => "Liquid Glass",
                UiMode::Terminal => "Audio Terminal (Classic)",
            }
            .to_string(),
        ),
        ("Theme", theme_name.to_string()),
        ("Audio Output", output),
        ("Equalizer", eq),
        (
            "Lyrics Mode",
            if app.settings.lyrics_display_mode == "original" {
                "Original lyrics"
            } else {
                "Romanized when supported"
            }
            .to_string(),
        ),
        (
            "Title Bar",
            if app.settings.title_bar_mode == "custom" {
                "Aurora custom"
            } else {
                "Native system"
            }
            .to_string(),
        ),
        (
            "Library",
            format!(
                "{} {}",
                app.tracks.len(),
                if app.tracks.len() == 1 { "track" } else { "tracks" }
            ),
        ),
    ];
    if glass {
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        for chunk in summaries.chunks(2) {
            rows.push(
                row(chunk
                    .iter()
                    .map(|(label, value)| {
                        Element::from(
                            container(
                                column![
                                    iced::widget::text(*label)
                                        .size(10.0)
                                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                                        .color(c(g.text_muted)),
                                    iced::widget::text(value.clone())
                                        .size(12.0)
                                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                                        .color(c(g.text)),
                                ]
                                .spacing(2),
                            )
                            .padding(iced::Padding {
                                top: t.s(0.7),
                                right: t.s(0.85),
                                bottom: t.s(0.7),
                                left: t.s(0.85),
                            })
                            .width(Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c(g.row))),
                                border: Border {
                                    color: c(g.border),
                                    width: 1.0,
                                    radius: 14.0.into(),
                                },
                                shadow: Shadow {
                                    color: c(g.highlight),
                                    offset: Vector::new(0.0, 1.0),
                                    blur_radius: 0.0,
                                },
                                ..Default::default()
                            }),
                        )
                    })
                    .chain(std::iter::once(Element::from(space().width(Fill))))
                    .take(2)
                    .collect::<Vec<Element<'_, Message>>>())
                .spacing(t.s(0.65))
                .width(Fill)
                .into(),
            );
        }
        column![
            iced::widget::text("Aurora is ready.")
                .size(t.sm())
                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                .color(c(g.text)),
            paragraph(
                app,
                "You can change these preferences later in Settings, and configure detailed equalizer bands from the Equalizer plugin."
            ),
            column(rows).spacing(t.s(0.65)).width(Fill),
        ]
        .spacing(t.s(0.75))
        .width(Fill)
        .into()
    } else {
        column![
            iced::widget::text("Aurora is ready.")
                .size(t.sm())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_bright)),
            paragraph(
                app,
                "You can change these preferences later in Settings, and configure detailed equalizer bands from the Equalizer plugin."
            ),
        ]
        .spacing(t.s(0.75))
        .width(Fill)
        .into()
    }
}

fn step_option<'a>(
    app: &'a App,
    label: &str,
    selected: bool,
    msg: Message,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    button(
        iced::widget::text(label.to_string())
            .size(if glass { 12.0 } else { t.xs() })
            .font(if selected {
                ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold)
            } else {
                ui_regular(app.settings.ui_mode)
            })
            .color(c(if glass {
                if selected { g.text_bright } else { g.text }
            } else if selected {
                t.text_bright
            } else {
                t.text_muted
            })),
    )
    .width(Fill)
    .padding(iced::Padding {
        top: t.s(0.625),
        right: t.s(0.75),
        bottom: t.s(0.625),
        left: t.s(0.75),
    })
    .on_press(msg)
    .style(move |_, _| {
        if glass {
            button::Style {
                background: Some(Background::Color(c(if selected {
                    g.accent_soft
                } else {
                    g.row
                }))),
                text_color: c(if selected { g.text_bright } else { g.text }),
                border: Border {
                    color: c(if selected { g.accent } else { g.border }),
                    width: 1.0,
                    radius: 16.0.into(),
                },
                shadow: Shadow {
                    color: c(if selected { g.accent_glow } else { g.highlight }),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: if selected { 14.0 } else { 0.0 },
                },
                snap: true,
            }
        } else {
            button::Style {
                background: Some(Background::Color(c(if selected {
                    t.invert_bg
                } else {
                    t.input
                }))),
                text_color: c(if selected { t.invert_text } else { t.text }),
                border: Border {
                    color: c(if selected { t.border_bright } else { t.border }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    })
    .into()
}
