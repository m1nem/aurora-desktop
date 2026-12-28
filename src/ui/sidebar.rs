use iced::widget::{button, column, container, row, space};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector};

use crate::icons;
use crate::state::{App, Message, NAV_ITEMS, NAV_ROUTES};
use crate::theme::{APP_VERSION, Tokens, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, logo_mark, regular, sans, sans_weight, weight,
};

fn nav_active_index(app: &App) -> Option<usize> {
    app.route.sidebar_index()
}

pub fn view(app: &App) -> Element<'_, Message> {
    match app.settings.ui_mode {
        UiMode::Glass => glass_sidebar(app),
        UiMode::Terminal => terminal_sidebar(app),
    }
}

fn glass_sidebar(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let g = t.glass;
    let width = t.s(14.0); // w-56
    let margin = t.s(0.75);
    let active_idx = nav_active_index(app);

    let brand_mark = container(logo_mark(t, t.s(1.25), t.glass.accent))
        .width(t.s(2.25))
        .height(t.s(2.25))
        .center_x(Length::Fixed(t.s(2.25)))
        .center_y(Length::Fixed(t.s(2.25)))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.accent_soft))),
            border: Border {
                color: c(g.border_strong),
                width: 1.0,
                radius: 16.0.into(),
            },
            shadow: Shadow {
                color: c(g.accent_glow),
                offset: Vector::new(0.0, 0.0),
                blur_radius: 20.0,
            },
            ..Default::default()
        });

    let version_pill = container(
        iced::widget::text(format!("v{APP_VERSION}"))
            .size(10.0)
            .font(weight(iced::font::Weight::Medium))
            .color(c(g.text)),
    )
    .padding(iced::Padding {
        top: t.s(0.25),
        right: t.s(0.65),
        bottom: t.s(0.25),
        left: t.s(0.65),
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

    let brand = container(
        row![
            brand_mark,
            iced::widget::text("AuroraMP")
                .size(t.sm())
                .font(sans_weight(iced::font::Weight::Semibold))
                .color(c(g.text)),
            space().width(Fill),
            version_pill,
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding {
        top: t.s(0.25),
        right: t.s(0.5),
        bottom: t.s(1.0),
        left: t.s(0.5),
    });

    let nav = column(
        NAV_ITEMS
            .iter()
            .zip(NAV_ROUTES.iter())
            .enumerate()
            .map(|(idx, ((_, _, title, icon_name), route))| {
                let active = active_idx == Some(idx);
                let color = if active { g.text } else { g.text_muted };
                let icon_color = if active { g.accent } else { g.text_muted };
                let icon_bytes = icons::by_name(icon_name).unwrap_or(icons::HOUSE);
                let font = if active {
                    sans_weight(iced::font::Weight::Semibold)
                } else {
                    sans()
                };
                let dot: Element<'_, Message> = if active {
                    container(space())
                        .width(Length::Fixed(6.0))
                        .height(Length::Fixed(6.0))
                        .style(move |_: &iced::Theme| container::Style {
                            background: Some(Background::Color(c(g.accent))),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 999.0.into(),
                            },
                            shadow: Shadow {
                                color: c(g.accent_glow),
                                offset: Vector::new(0.0, 0.0),
                                blur_radius: 10.0,
                            },
                            ..Default::default()
                        })
                        .into()
                } else {
                    space().width(0).into()
                };
                let content = row![
                    icon(icon_bytes, 16.0, c(icon_color)),
                    iced::widget::text(*title)
                        .size(13.0)
                        .font(font)
                        .color(c(color)),
                    space().width(Fill),
                    dot,
                ]
                .spacing(t.s(0.75))
                .align_y(Alignment::Center);

                button(content)
                    .width(Fill)
                    .padding(iced::Padding {
                        top: t.s(0.625),
                        right: t.s(0.75),
                        bottom: t.s(0.625),
                        left: t.s(0.75),
                    })
                    .on_press(Message::Route(route.clone()))
                    .style(move |_, status| {
                        let hovered = matches!(
                            status,
                            button::Status::Hovered | button::Status::Pressed
                        );
                        let bg = if active {
                            Background::Gradient(iced::Gradient::Linear(
                                iced::gradient::Linear::new(0.0).add_stops([
                                    iced::gradient::ColorStop {
                                        offset: 0.0,
                                        color: c(g.accent_soft),
                                    },
                                    iced::gradient::ColorStop {
                                        offset: 1.0,
                                        color: c(g.row),
                                    },
                                ]),
                            ))
                        } else if hovered {
                            Background::Color(c(g.row))
                        } else {
                            Background::Color(Color::TRANSPARENT)
                        };
                        button::Style {
                            background: Some(bg),
                            text_color: c(color),
                            border: Border {
                                color: if active { c(g.accent) } else { Color::TRANSPARENT },
                                width: 1.0,
                                radius: 16.0.into(),
                            },
                            shadow: if active {
                                Shadow {
                                    color: c(g.accent_glow),
                                    offset: Vector::new(0.0, 0.0),
                                    blur_radius: 12.0,
                                }
                            } else {
                                Shadow::default()
                            },
                            snap: true,
                        }
                    })
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>(),
    )
    .spacing(t.s(0.25))
    .width(Fill);

    let whats_new = button(
        row![
            icon(icons::SPARKLES, 14.0, c(g.accent)),
            iced::widget::text("What's New")
                .size(12.0)
                .font(sans_weight(iced::font::Weight::Medium))
                .color(c(g.text)),
            space().width(Fill),
            container(
                iced::widget::text(format!("v{APP_VERSION}"))
                    .size(10.0)
                    .font(weight(iced::font::Weight::Medium))
                    .color(c(g.text))
            )
            .padding([2, 7])
            .style(move |_| container::Style {
                background: Some(Background::Color(c(g.row))),
                border: Border {
                    color: c(g.border),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            }),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding(iced::Padding {
        top: t.s(0.625),
        right: t.s(0.75),
        bottom: t.s(0.625),
        left: t.s(0.75),
    })
    .on_press(Message::OpenChangelog)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
            text_color: c(g.text),
            border: Border {
                color: c(if hovered { g.accent } else { g.border }),
                width: 1.0,
                radius: 16.0.into(),
            },
            shadow: Shadow {
                color: c(g.highlight),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            snap: true,
        }
    });

    let customize_pill = button(
        row![
            icon(icons::SPARKLES, 12.0, c(g.text)),
            iced::widget::text("Customize")
                .size(11.0)
                .font(sans_weight(iced::font::Weight::Medium))
                .color(c(g.text)),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding {
        top: t.s(0.25),
        right: t.s(0.65),
        bottom: t.s(0.25),
        left: t.s(0.65),
    })
    .on_press(Message::Route(crate::state::Route::Marketplace))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(c(g.row))),
            text_color: c(g.text),
            border: Border {
                color: c(if hovered { g.accent } else { g.border }),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    });

    let dev_docs = button(
        iced::widget::text("Dev Docs")
            .size(10.0)
            .font(sans())
            .color(c(g.text_muted)),
    )
    .padding(0)
    .on_press(Message::Route(crate::state::Route::Developers))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: None,
            text_color: if hovered {
                c(g.text)
            } else {
                c(g.text_muted)
            },
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        }
    });

    let accent_dot = container(space())
        .width(Length::Fixed(10.0))
        .height(Length::Fixed(10.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.accent))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(g.accent_glow),
                offset: Vector::new(0.0, 0.0),
                blur_radius: 10.0,
            },
            ..Default::default()
        });

    let sidebar_card = container(
        column![
            row![
                iced::widget::text(app.settings.theme.name())
                    .size(12.0)
                    .font(sans_weight(iced::font::Weight::Medium))
                    .color(c(g.text)),
                space().width(Fill),
                accent_dot,
            ]
            .align_y(Alignment::Center),
            row![customize_pill, space().width(Fill), dev_docs]
                .padding(iced::Padding {
                    top: t.s(0.5),
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .align_y(Alignment::Center),
        ]
        .spacing(t.s(0.5)),
    )
    .padding(t.s(0.75))
    .width(Fill)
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

    let inner = container(
        column![
            column![brand, nav].width(Fill),
            space().height(Fill),
            column![whats_new, sidebar_card]
                .spacing(t.s(0.5))
                .width(Fill)
        ]
        .height(Fill)
        .width(Fill)
        .spacing(0),
    )
    .width(width)
    .height(Fill)
    .padding(t.s(0.85))
    .style(move |_| container::Style {
        text_color: Some(c(g.text)),
        background: Some(Background::Color(c(g.surface))),
        border: Border {
            color: c(g.border),
            width: 1.0,
            radius: 24.0.into(),
        },
        shadow: Shadow {
            color: c(g.shadow),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 24.0,
        },
        snap: true,
    });

    container(inner)
        .padding(iced::Padding {
            top: margin,
            right: 0.0,
            bottom: margin,
            left: margin,
        })
        .width(Length::Fixed(width + margin))
        .height(Fill)
        .into()
}

fn terminal_sidebar(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let width = t.s(14.0);
    let active_idx = nav_active_index(app);

    let brand = container(
        column![
            row![
                row![
                    logo_mark(t, 20.0, t.border_bright),
                    row![
                        iced::widget::text("AURORA")
                            .size(t.sm())
                            .font(weight(iced::font::Weight::Bold))
                            .color(c(t.text_bright)),
                        iced::widget::text("_MP")
                            .size(t.sm())
                            .font(weight(iced::font::Weight::Bold))
                            .color(c(t.border_bright)),
                    ]
                    .spacing(0)
                    .align_y(Alignment::Center),
                ]
                .spacing(t.s(0.5))
                .align_y(Alignment::Center),
                space().width(Fill),
                iced::widget::text("LOCAL")
                    .size(10.0)
                    .font(regular())
                    .color(c(t.text_dim)),
            ]
            .width(Fill)
            .align_y(Alignment::Center),
            container(space())
                .width(Fill)
                .height(1)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(t.border))),
                    ..Default::default()
                }),
        ]
        .spacing(t.s(0.75)),
    )
    .width(Fill)
    .padding(iced::Padding {
        top: 0.0,
        right: 0.0,
        bottom: t.s(0.75),
        left: 0.0,
    });

    let nav = column(
        NAV_ITEMS
            .iter()
            .zip(NAV_ROUTES.iter())
            .enumerate()
            .map(|(idx, ((num, label, _, _), route))| {
                let active = active_idx == Some(idx);
                let content = row![
                    iced::widget::text(if active { ">" } else { " " })
                        .size(t.xs())
                        .font(weight(iced::font::Weight::Bold))
                        .color(c(if active { t.invert_text } else { t.text_muted })),
                    iced::widget::text(*num)
                        .size(t.xs())
                        .font(regular())
                        .color(c(if active { t.invert_text } else { t.text_dim })),
                    space().width(t.s(0.5)),
                    iced::widget::text(*label)
                        .size(t.xs())
                        .font(if active {
                            weight(iced::font::Weight::Semibold)
                        } else {
                            weight(iced::font::Weight::Medium)
                        })
                        .color(c(if active { t.invert_text } else { t.text_muted })),
                ]
                .align_y(Alignment::Center);

                button(container(content).width(Length::Fixed(t.s(1.0))).center_x(Length::Fixed(t.s(1.0))))
                    .width(Fill)
                    .padding(iced::Padding {
                        top: t.s(0.375),
                        right: t.s(0.5),
                        bottom: t.s(0.375),
                        left: t.s(0.5),
                    })
                    .on_press(Message::Route(route.clone()))
                    .style(move |_, status| btn_style(t, UiMode::Terminal, if active { ButtonKind::Primary } else { ButtonKind::Ghost }, status))
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>(),
    )
    .spacing(t.s(0.25))
    .width(Fill);

    // Wrap nav labels cleanly: the number column is fixed-width, label follows.
    let nav = column(
        NAV_ITEMS
            .iter()
            .zip(NAV_ROUTES.iter())
            .enumerate()
            .map(|(idx, ((num, label, _, _), route))| {
                let active = active_idx == Some(idx);
                let content = row![
                    container(
                        iced::widget::text(if active { ">" } else { " " })
                            .size(t.xs())
                            .font(weight(iced::font::Weight::Bold))
                            .color(c(if active { t.invert_text } else { t.text_muted }))
                    )
                    .width(t.s(1.0)),
                    iced::widget::text(*num)
                        .size(t.xs())
                        .font(regular())
                        .color(c(if active { t.invert_text } else { t.text_dim })),
                    iced::widget::text(*label)
                        .size(t.xs())
                        .font(if active {
                            weight(iced::font::Weight::Semibold)
                        } else {
                            weight(iced::font::Weight::Medium)
                        })
                        .color(c(if active { t.invert_text } else { t.text_muted })),
                ]
                .spacing(t.s(0.375))
                .align_y(Alignment::Center);

                button(content)
                    .width(Fill)
                    .padding(iced::Padding {
                        top: t.s(0.375),
                        right: t.s(0.5),
                        bottom: t.s(0.375),
                        left: t.s(0.5),
                    })
                    .on_press(Message::Route(route.clone()))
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
                                background: None,
                                text_color: c(if hovered { t.text_bright } else { t.text_muted }),
                                border: Border {
                                    color: if hovered { c(t.border) } else { Color::TRANSPARENT },
                                    width: 1.0,
                                    radius: 0.0.into(),
                                },
                                shadow: Shadow::default(),
                                snap: true,
                            }
                        }
                    })
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>(),
    )
    .spacing(t.s(0.25))
    .width(Fill);
    let _ = nav;

    let theme_label = button(
        iced::widget::text(app.settings.theme.name())
            .size(10.0)
            .font(regular())
            .color(c(t.text_muted)),
    )
    .padding(iced::Padding {
        top: t.s(0.125),
        right: t.s(0.5),
        bottom: t.s(0.125),
        left: t.s(0.5),
    })
    .on_press(Message::Route(crate::state::Route::Marketplace))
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
    });

    let theme_row = container(
        row![
            iced::widget::text("Theme:")
                .size(11.0)
                .font(regular())
                .color(c(t.text_dim)),
            space().width(Fill),
            theme_label,
        ]
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding {
        top: t.s(0.5),
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    });

    let link = |label: &'static str, msg: Message| -> Element<'static, Message> {
        button(
            iced::widget::text(label)
                .size(10.0)
                .font(regular())
                .color(c(t.text_dim)),
        )
        .padding(0)
        .on_press(msg)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: None,
                text_color: c(if hovered { t.border_bright } else { t.text_dim }),
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
    };
    let links_top = row![
        link("[ CUSTOMIZE ]", Message::Route(crate::state::Route::Marketplace)),
        space().width(Fill),
        link("[ CHANGELOG ]", Message::OpenChangelog),
    ]
    .spacing(t.s(0.5))
    .width(Fill)
    .align_y(Alignment::Center);
    let links_bottom = row![
        link("[ DEV DOCS ]", Message::Route(crate::state::Route::Developers)),
        space().width(Fill),
    ]
    .spacing(0)
    .width(Fill)
    .align_y(Alignment::Center);

    let bottom = column![theme_row, links_top, links_bottom]
        .spacing(t.s(0.5))
        .width(Fill);

    let inner = container(
        column![
            column![brand, nav].spacing(t.s(0.5)).width(Fill),
            space().height(Fill),
            bottom,
        ]
        .height(Fill)
        .width(Fill),
    )
    .width(width)
    .height(Fill)
    .padding(t.s(1.0))
    .style(move |_| container::Style {
        text_color: Some(c(t.text)),
        background: Some(Background::Color(c(t.panel))),
        border: Border {
            color: c(t.border),
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    });

    let _ = brand;
    inner.into()
}
