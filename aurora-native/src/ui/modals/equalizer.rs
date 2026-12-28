use iced::widget::{button, column, container, row, scrollable, slider, space};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::settings::{EQUALIZER_BANDS, EQUALIZER_PRESETS};
use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, chunk_rows, glass_toggle, icon, panel_style, regular,
    scroll_style, slider_style, terminal_toggle, ui_regular, ui_weight,
};

/// Port of `src/components/EqualizerSettingsModal.tsx`.
pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let enabled = app.settings.equalizer_enabled;
    let preset_name = app.settings.selected_preset_name();

    let close_content: Element<'_, Message> = if glass {
        icon(icons::X, 16.0, c(g.text_muted))
    } else {
        iced::widget::text("[ CLOSE ]")
            .size(10.0)
            .font(regular())
            .color(c(t.text_muted))
            .into()
    };
    let close = button(close_content)
    .padding(if glass {
        iced::Padding { top: 6.0, right: 8.0, bottom: 6.0, left: 8.0 }
    } else {
        iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 }
    })
    .on_press(Message::CloseEqualizer)
    .style(move |_, status| {
        if glass {
            btn_style(t, mode, ButtonKind::Pill, status)
        } else {
            btn_style(t, mode, ButtonKind::Subtle, status)
        }
    });

    let eyebrow = iced::widget::text(if glass {
        "Marketplace · Equalizer"
    } else {
        "AuroraMP / Marketplace / Plugins / Equalizer"
    })
    .size(if glass { 11.0 } else { 10.0 })
    .font(ui_regular(mode))
    .color(c(if glass { g.text_muted } else { t.text_dim }));

    let title = iced::widget::text("Equalizer Settings")
        .size(if glass { t.base() } else { t.sm() })
        .font(ui_weight(mode, iced::font::Weight::Semibold))
        .color(c(if glass { g.text } else { t.text_bright }));

    let header = container(
        row![
            column![eyebrow, title].spacing(2).width(Fill),
            close,
        ]
        .align_y(Alignment::Start)
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| container::Style {
        border: Border {
            color: c(if glass { g.border } else { t.border }),
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let enable_control: Element<'_, Message> = if glass {
        row![
            glass_toggle(enabled, Message::SetEqualizerEnabled(!enabled), t),
            iced::widget::text("Enable real-time equalizer")
                .size(12.0)
                .font(ui_regular(mode))
                .color(c(g.text)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            terminal_toggle(enabled, Message::SetEqualizerEnabled(!enabled), t),
            iced::widget::text("Enable real-time equalizer")
                .size(11.0)
                .font(regular())
                .color(c(t.text_bright)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
    };
    let status_text = format!(
        "{} · Active profile: {}",
        if enabled { "DSP enabled" } else { "Bypassed" },
        preset_name
    );
    let status: Element<'_, Message> = if glass {
        container(
            iced::widget::text(status_text)
                .size(11.0)
                .font(ui_regular(mode))
                .color(c(g.text_muted)),
        )
        .padding([4, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.row))),
            border: Border {
                color: c(g.border),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        })
        .into()
    } else {
        iced::widget::text(status_text)
            .size(10.0)
            .font(regular())
            .color(c(t.text_dim))
            .into()
    };
    let top_controls = row![enable_control, space().width(Fill), status]
        .align_y(Alignment::Center)
        .width(Fill);

    let mut preset_children: Vec<Element<'_, Message>> = Vec::new();
    for (id, name, _) in EQUALIZER_PRESETS {
        let selected = app.settings.equalizer_preset == id;
        let label = if glass { name.to_string() } else { format!("[ {name} ]") };
        preset_children.push(
            button(
                iced::widget::text(label)
                    .size(if glass { t.xs() } else { 10.0 })
                    .font(ui_regular(mode))
                    .color(c(if selected {
                        if glass { g.accent_contrast } else { t.invert_text }
                    } else if glass {
                        g.text
                    } else {
                        t.text_muted
                    })),
            )
            .padding([5, 10])
            .on_press(Message::SetEqualizerPreset(id.to_string()))
            .style(move |_, button_status| {
                let hovered = matches!(
                    button_status,
                    button::Status::Hovered | button::Status::Pressed
                );
                if glass {
                    button::Style {
                        background: Some(Background::Color(c(if selected {
                            g.accent
                        } else if hovered {
                            g.row_hover
                        } else {
                            g.row
                        }))),
                        text_color: c(g.text),
                        border: Border {
                            color: c(if selected { g.accent } else { g.border }),
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                } else {
                    button::Style {
                        background: Some(Background::Color(c(if selected {
                            t.invert_bg
                        } else if hovered {
                            t.hover
                        } else {
                            t.panel
                        }))),
                        text_color: c(t.text),
                        border: Border {
                            color: c(if selected || hovered {
                                t.border_bright
                            } else {
                                t.border
                            }),
                            width: 1.0,
                            radius: 0.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                }
            })
            .into(),
        );
    }
    let preset_rows = chunk_rows(preset_children, 4, t.s(0.375), false);

    let reset_label: Element<'_, Message> = if glass {
        row![
            icon(icons::ROTATE_CCW, 14.0, c(g.text)),
            iced::widget::text("Reset to Flat")
                .size(t.xs())
                .font(ui_regular(mode))
                .color(c(g.text)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        iced::widget::text("[ RESET TO FLAT ]")
            .size(10.0)
            .font(regular())
            .color(c(t.text_muted))
            .into()
    };
    let reset = button(reset_label)
        .padding([6, 12])
        .on_press(Message::ResetEqualizer)
        .style(move |_, button_status| {
            if glass {
                btn_style(t, mode, ButtonKind::Pill, button_status)
            } else {
                btn_style(t, mode, ButtonKind::Subtle, button_status)
            }
        });

    let mut band_rows: Vec<Element<'_, Message>> = Vec::new();
    for row_idx in 0..5 {
        let mut cells: Vec<Element<'_, Message>> = Vec::new();
        for col in 0..2 {
            let band = row_idx + col * 5;
            let (label, _freq) = EQUALIZER_BANDS[band];
            let gain = app.settings.equalizer_gains.get(band).copied().unwrap_or(0.0);
            let value_text = format!(
                "{}{:.1} dB",
                if gain > 0.0 { "+" } else { "" },
                gain
            );
            let slider = slider(-12.0..=12.0, gain, move |v| {
                Message::SetEqualizerGain(band, v)
            })
            .step(0.5_f32)
            .style(slider_style(t, mode))
            .width(Fill);
            let cell = row![
                container(
                    iced::widget::text(label)
                        .size(11.0)
                        .font(if glass { ui_regular(mode) } else { regular() })
                        .color(c(if glass { t.text_muted } else { t.text_muted }))
                )
                .width(Length::Fixed(t.s(4.5))),
                slider,
                container(
                    iced::widget::text(value_text)
                        .size(11.0)
                        .font(regular())
                        .color(c(if glass { g.text } else { t.text_bright }))
                )
                .width(Length::Fixed(t.s(4.5)))
                .align_x(Alignment::End),
            ]
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .width(Fill);
            cells.push(cell.into());
        }
        band_rows.push(row(cells).spacing(t.s(1.25)).width(Fill).into());
    }

    let divider = container(space())
        .width(Fill)
        .height(Length::Fixed(1.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass { g.border } else { t.border }))),
            ..Default::default()
        });

    let body = column![
        top_controls,
        divider,
        iced::widget::text("EQUALIZER PRESET")
            .size(10.0)
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_dim })),
        column(preset_rows).spacing(t.s(0.375)).width(Fill),
        reset,
        iced::widget::text(
            "Presets immediately update the native 10-band DSP. Moving any band switches the active profile to Custom."
        )
        .size(10.0)
        .font(ui_regular(mode))
        .color(c(if glass { g.text_muted } else { t.text_muted })),
        column(band_rows).spacing(t.s(0.75)).width(Fill),
    ]
    .spacing(t.s(0.75))
    .width(Fill);

    let body_scroll = scrollable(
        container(body)
            .padding(iced::Padding { top: t.s(1.0), right: t.s(1.25), bottom: t.s(1.0), left: t.s(1.25) })
            .width(Fill),
    )
    .height(Length::Fixed(510.0))
    .width(Fill)
    .style(scroll_style(t, mode));

    let card = column![header, body_scroll].width(Fill).height(Length::Shrink);
    let panel = container(card)
        .width(Length::Fixed(760.0))
        .style(move |_| {
            if glass {
                container::Style {
                    text_color: Some(c(g.text)),
                    background: Some(Background::Color(c(g.modal))),
                    border: Border {
                        color: c(g.modal_border),
                        width: 1.0,
                        radius: 24.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba8(0, 0, 0, 0.45),
                        offset: Vector::new(0.0, 20.0),
                        blur_radius: 48.0,
                    },
                    snap: true,
                }
            } else {
                panel_style(t, mode, false)
            }
        });

    container(panel)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                0.0,
                0.0,
                0.0,
                if glass { 0.45 } else { 0.7 },
            ))),
            ..Default::default()
        })
        .into()
}
