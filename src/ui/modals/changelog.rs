use iced::widget::{button, column, container, row, scrollable, space, stack};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::changelog::{GITHUB_URL, RELEASES_URL};
use crate::icons;
use crate::state::{App, Message};
use crate::theme::{APP_VERSION, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, frosted_panel_style, glass_snapshot_layer, icon, logo_tile, regular,
    scroll_style, ui_regular, ui_weight, weight,
};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let glass_effects = glass && app.settings.glass_effects;
    let g = t.glass;
    let open_t = if glass && app.settings.animations_enabled && app.anim_targets.contains_key("changelog") {
        crate::state::ease_out_cubic(app.anim_value("changelog").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let state = &app.changelog;
    let pending = state.pending_version.clone();
    let range_label = state
        .result
        .as_ref()
        .map(|r| r.range_label.clone())
        .unwrap_or_else(|| {
            if let Some(prev) = &pending {
                format!("v{} → v{APP_VERSION}", prev.trim_start_matches('v'))
            } else {
                "Latest release notes".to_string()
            }
        });
    let external_url = state
        .result
        .as_ref()
        .map(|r| {
            if r.ok {
                r.url.clone()
            } else if r.failure.as_deref() == Some("unpublished") {
                RELEASES_URL.to_string()
            } else if !r.compare_url.is_empty() {
                r.compare_url.clone()
            } else {
                RELEASES_URL.to_string()
            }
        })
        .unwrap_or_else(|| {
            if let Some(prev) = &pending {
                format!(
                    "{GITHUB_URL}/compare/v{}...v{APP_VERSION}",
                    prev.trim_start_matches('v')
                )
            } else {
                RELEASES_URL.to_string()
            }
        });
    let github_label = if glass { "Open GitHub Releases" } else { "[ OPEN GITHUB RELEASES ]" };

    let header = if glass {
        container(
            row![
                logo_tile(40.0),
                column![
                    iced::widget::text(format!("What's New in v{APP_VERSION}"))
                        .size(t.lg())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(g.text_bright)),
                    container(
                        iced::widget::text(range_label)
                            .size(10.0)
                            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                            .color(c(g.text_muted)),
                    )
                    .padding(iced::Padding { top: 4.0, right: 10.0, bottom: 4.0, left: 10.0 })
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(g.row))),
                        border: Border { color: c(g.border), width: 1.0, radius: 999.0.into() },
                        shadow: Shadow { color: c(g.highlight), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 },
                        ..Default::default()
                    }),
                ]
                .spacing(6)
                .width(Fill),
                close_button(app, true),
            ]
            .spacing(t.s(0.75))
            .align_y(Alignment::Start)
            .width(Fill),
        )
        .padding(iced::Padding {
            top: t.s(1.1),
            right: t.s(1.5),
            bottom: t.s(1.1),
            left: t.s(1.5),
        })
        .width(Fill)
        .style(move |_| container::Style { border: Border::default(), ..Default::default() })
    } else {
        container(
            row![
                logo_tile(40.0),
                column![
                    iced::widget::text(format!("What's New in v{APP_VERSION}"))
                        .size(t.base())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(t.text_bright)),
                    iced::widget::text(range_label)
                        .size(10.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(t.text_muted)),
                ]
                .spacing(4)
                .width(Fill),
                close_button(app, false),
            ]
            .spacing(t.s(0.75))
            .align_y(Alignment::Start)
            .width(Fill),
        )
        .padding(t.s(1.25))
        .width(Fill)
        .style(move |_| container::Style { border: Border::default(), ..Default::default() })
    };

    let mut body_children: Vec<Element<'_, Message>> = Vec::new();
    if state.loading {
        let skeleton_color = if glass { g.row } else { t.input };
        let border_color = if glass { g.border } else { t.border };
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        for width in [92.0_f32, 78.0, 86.0, 64.0, 74.0] {
            rows.push(
                container(space())
                    .width(Length::FillPortion((width / 10.0) as u16))
                    .height(14)
                    .style(move |_: &iced::Theme| container::Style {
                        background: Some(Background::Color(c(skeleton_color))),
                        border: Border { color: c(border_color), width: 1.0, radius: 999.0.into() },
                        ..Default::default()
                    })
                    .into(),
            );
        }
        body_children.push(column(rows).spacing(10).width(Fill).into());
    } else if let Some(result) = &state.result {
        if result.ok && !result.bullets.is_empty() {
            let mut bullets: Vec<Element<'_, Message>> = Vec::new();
            for bullet in &result.bullets {
                bullets.push(
                    row![
                        container(space())
                            .width(6)
                            .height(6)
                            .style(move |_: &iced::Theme| container::Style {
                                background: Some(Background::Color(c(if glass { g.accent } else { t.border_bright }))),
                                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() },
                                shadow: Shadow {
                                    color: c(if glass { g.accent_glow } else { t.border_bright.with_alpha(0.35) }),
                                    offset: Vector::new(0.0, 0.0),
                                    blur_radius: 8.0,
                                },
                                ..Default::default()
                            }),
                        iced::widget::text(bullet.clone())
                            .size(13.0)
                            .font(ui_regular(app.settings.ui_mode))
                            .color(c(if glass { g.text } else { t.text })),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Start)
                    .width(Fill)
                    .into(),
                );
            }
            body_children.push(column(bullets).spacing(10).width(Fill).into());
        } else if result.ok {
            body_children.push(info_banner(
                app,
                "No notable changes were listed for this range.".to_string(),
                None,
            ));
        } else {
            let failure = result.failure.as_deref().unwrap_or("unavailable");
            let title = if failure == "unpublished" {
                format!("Release notes for v{APP_VERSION} aren't published yet.")
            } else if failure == "offline" {
                "Couldn't reach GitHub right now.".to_string()
            } else {
                "Changelog notes are unavailable right now.".to_string()
            };
            let text = if failure == "unpublished" {
                "Once the release tag is pushed, the notes will appear here automatically. You can compare the range on GitHub meanwhile."
            } else {
                "Check your connection and try again later. You can still view releases and commit history on GitHub."
            };
            body_children.push(info_banner(app, title, Some(text.to_string())));
        }
    } else if !state.loading {
        body_children.push(info_banner(
            app,
            "Changelog notes are unavailable right now.".to_string(),
            Some("Open What's New again to retry the GitHub lookup.".to_string()),
        ));
    }

    let body_height = 400.0_f32;
    let scroll_content = column(body_children)
        .spacing(t.s(0.625))
        .width(Fill)
        .padding(iced::Padding {
            top: 2.0,
            right: 20.0,
            bottom: 38.0,
            left: 0.0,
        });
    let slim_scrollbar = iced::widget::scrollable::Scrollbar::default()
        .width(5.0)
        .scroller_width(5.0)
        .margin(6.0);
    let scroll = scrollable(scroll_content)
        .direction(iced::widget::scrollable::Direction::Vertical(slim_scrollbar))
        .height(Length::Fixed(body_height))
        .width(Fill)
        .style(scroll_style(t, app.settings.ui_mode));
    let fade_color = if glass {
        if glass_effects {
            Color::from_rgba8(7, 19, 23, 0.90)
        } else {
            c(g.modal)
        }
    } else {
        c(t.panel)
    };
    let fade = container(space())
        .width(Fill)
        .height(Length::Fixed(32.0))
        .style(move |_| container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(
                iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                    iced::gradient::ColorStop { offset: 0.0, color: Color { a: 0.0, ..fade_color } },
                    iced::gradient::ColorStop { offset: 1.0, color: fade_color },
                ]),
            ))),
            ..Default::default()
        });
    let fade_layer: Element<'_, Message> = column![space().height(Fill), fade]
        .width(Fill)
        .height(Fill)
        .into();
    let body = container(
        stack(vec![scroll.into(), fade_layer])
            .width(Fill)
            .height(Length::Fixed(body_height)),
    )
    .padding(iced::Padding {
        top: t.s(0.75),
        right: t.s(1.25),
        bottom: 0.0,
        left: t.s(1.5),
    })
    .width(Fill)
    .height(Length::Fixed(body_height + t.s(0.75)));

    let footer = container(
        row![
            if glass {
                Element::from(
                    button(
                        row![
                            icon(icons::EXTERNAL_LINK, 14.0, c(g.text)),
                            iced::widget::text(github_label)
                                .size(11.0)
                                .font(ui_regular(app.settings.ui_mode))
                                .color(c(g.text)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding(iced::Padding { top: t.s(0.55), right: t.s(1.0), bottom: t.s(0.55), left: t.s(1.0) })
                    .on_press(Message::OpenExternal(external_url.clone()))
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                            text_color: c(g.text),
                            border: Border {
                                color: c(if hovered { g.accent } else { g.border_strong }),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        }
                    }),
                )
            } else {
                Element::from(
                    button(
                        iced::widget::text(github_label)
                            .size(11.0)
                            .font(ui_regular(app.settings.ui_mode))
                            .color(c(t.text_muted)),
                    )
                    .padding(iced::Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 })
                    .on_press(Message::OpenExternal(external_url.clone()))
                    .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status)),
                )
            },
            space().width(Fill),
            if glass {
                Element::from(
                    button(
                        row![
                            icon(icons::CHECK, 14.0, c(g.accent_contrast)),
                            iced::widget::text("Got it")
                                .size(13.0)
                                .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
                                .color(c(g.accent_contrast)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding(iced::Padding { top: t.s(0.55), right: t.s(1.0), bottom: t.s(0.55), left: t.s(1.0) })
                    .on_press(Message::DismissChangelog)
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(c(g.accent))),
                        text_color: c(g.accent_contrast),
                        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() },
                        shadow: Shadow { color: c(g.accent_glow).scale_alpha(0.35), offset: Vector::new(0.0, 3.0), blur_radius: 10.0 },
                        snap: true,
                    }),
                )
            } else {
                Element::from(small_terminal(app, "[ GOT IT ]", Message::DismissChangelog, ButtonKind::Primary))
            },
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .padding(iced::Padding {
            top: t.s(1.0),
            right: t.s(1.5),
            bottom: t.s(1.0),
            left: t.s(1.5),
        })
        .width(Fill),
    )
    .width(Fill)
    .style(move |_| container::Style { border: Border::default(), ..Default::default() });

    let panel_col = column![header, body, footer]
        .width(Length::Fixed(640.0));
    let panel = container(panel_col)
        .width(Length::Fixed(640.0))
        .max_height(760.0)
        .style(move |_| frosted_panel_style(t, app.settings.ui_mode, glass_effects, 20.0));

    let panel_layer: Element<'_, Message> = container(panel)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .padding(iced::Padding {
            top: 24.0 - (1.0 - open_t) * 8.0,
            right: 24.0,
            bottom: 24.0 + (1.0 - open_t) * 8.0,
            left: 24.0,
        })
        .into();
    let scrim_alpha = (if glass {
        if glass_effects { 0.24 } else { 0.84 }
    } else {
        0.78
    }) * open_t;
    let scrim: Element<'_, Message> = container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(2, 7, 10, scrim_alpha))),
            ..Default::default()
        })
        .into();
    let mut layers = stack(vec![panel_layer]).push_under(scrim);
    if let Some(snapshot) = glass_snapshot_layer(app) {
        layers = layers.push_under(snapshot);
    }
    layers.into()
}

fn close_button<'a>(app: &'a App, glass: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let g = t.glass;
    let content: Element<'a, Message> = if glass {
        icon(icons::X, 12.0, c(g.text_muted))
    } else {
        iced::widget::text("[ CLOSE ]")
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(t.text_muted))
            .into()
    };
    let mut b = button(content).on_press(Message::DismissChangelog);
    if glass {
        return b.width(26).height(26).padding(7).style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(g.row))),
                text_color: c(g.text_muted),
                border: Border {
                    color: c(if hovered { g.border_strong } else { g.border }),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow { color: c(g.highlight), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 },
                snap: true,
            }
        }).into()
    } else {
        b.padding(iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
            .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status))
            .into()
    }
}

fn info_banner<'a>(app: &'a App, title: String, text: Option<String>) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let mut col = column![
        iced::widget::text(title)
            .size(12.0)
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Medium))
            .color(c(if glass { g.text_bright } else { t.text_bright })),
    ]
    .spacing(6)
    .width(Fill);
    if let Some(text) = text {
        col = col.push(
            iced::widget::text(text)
                .size(12.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
        );
    }
    container(col)
        .padding(iced::Padding { top: 12.0, right: 14.0, bottom: 12.0, left: 14.0 })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass { g.accent_soft } else { t.panel }))),
            border: Border {
                color: c(if glass { g.border } else { t.border }),
                width: 1.0,
                radius: if glass { 14.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        })
        .into()
}

fn small_terminal<'a>(
    app: &'a App,
    label: &'a str,
    msg: Message,
    kind: ButtonKind,
) -> Element<'a, Message> {
    let t = app.tokens;
    button(
        iced::widget::text(label)
            .size(11.0)
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(t.text_bright)),
    )
    .padding(iced::Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 })
    .on_press(msg)
    .style(move |_, status| btn_style(t, UiMode::Terminal, kind, status))
    .into()
}
