use iced::widget::{button, column, container, image, mouse_area, row, space, stack, text_input};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Length, Shadow,
};

use crate::icons;
use crate::state::{App, ContextSource, Message};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, regular, ui_regular, ui_weight, weight,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowIconKind {
    Neutral,
    Danger,
    Reorder,
}

fn blend_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let k = t.clamp(0.0, 1.0);
    let mixed = a.mix(b, k);
    mixed.with_alpha((a.a + (b.a - a.a) * k).clamp(0.0, 1.0))
}

/// Shared compact circular row action button used for add/play/trash/reorder
/// actions across Library, Playlists, Queue, and Home. Hover tint, border,
/// shadow lift, and icon scale are time-interpolated via `AnimHover` and obey
/// the global Animations setting.
#[allow(clippy::too_many_arguments)]
pub fn circular_action_button<'a>(
    app: &'a App,
    anim_id: String,
    icon_bytes: &'static [u8],
    icon_size: f32,
    kind: RowIconKind,
    active: bool,
    enabled: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let diameter = 28.0_f32;
    if !glass {
        let fg = if !enabled {
            t.text_dim
        } else if kind == RowIconKind::Danger {
            t.danger
        } else {
            t.text_muted
        };
        return button(icon(icon_bytes, icon_size, c(fg)))
            .width(diameter)
            .height(diameter)
            .padding(6)
            .on_press_maybe(if enabled { on_press } else { None })
            .style(move |_, status| {
                btn_style(
                    t,
                    UiMode::Terminal,
                    if kind == RowIconKind::Danger {
                        ButtonKind::Danger
                    } else {
                        ButtonKind::Subtle
                    },
                    status,
                )
            })
            .into();
    }
    let g = t.glass;
    let hover = app.anim_value(&anim_id).clamp(0.0, 1.0);
    let h = if enabled { hover } else { 0.0 };
    let danger_fg = if t.dark {
        t.danger.mix(g.text_bright, 0.28)
    } else {
        t.danger
    };
    let (base_bg, base_border, base_fg, hover_bg, hover_border, hover_fg, glow) = match kind {
        RowIconKind::Neutral if active => (
            g.accent,
            Rgba::rgba(0, 0, 0, 0.0),
            g.accent_contrast,
            g.accent.mix(g.text_bright, 0.16),
            t.overlay_rim(),
            g.accent_contrast,
            g.accent_glow,
        ),
        RowIconKind::Neutral => (
            g.row.with_alpha(0.62),
            g.border.with_alpha(0.80),
            g.text,
            g.accent_soft,
            g.accent,
            g.accent,
            g.accent_glow,
        ),
        RowIconKind::Danger => (
            g.row.with_alpha(0.50),
            g.border.with_alpha(0.70),
            g.text_muted,
            danger_fg.with_alpha(0.14),
            danger_fg.with_alpha(0.68),
            danger_fg,
            danger_fg.with_alpha(0.22),
        ),
        RowIconKind::Reorder => (
            g.row_hover.with_alpha(0.80),
            g.border_strong,
            g.text_bright.mix(g.text, 0.22),
            g.accent_soft,
            g.accent,
            g.accent,
            g.accent_glow,
        ),
    };
    let border_rgba = if kind == RowIconKind::Neutral && active && h > 0.0 {
        hover_border
    } else {
        blend_rgba(base_border, hover_border, h)
    };
    let bg = if !enabled {
        g.row.with_alpha(0.22)
    } else {
        blend_rgba(base_bg, hover_bg, h)
    };
    let border_color = if !enabled {
        g.border.with_alpha(0.35)
    } else {
        border_rgba
    };
    let fg = if !enabled {
        g.text_muted.with_alpha(0.28)
    } else {
        blend_rgba(base_fg, hover_fg, h)
    };
    let shadow_color = if !enabled {
        glow.with_alpha(0.0)
    } else if h > 0.01 {
        glow.with_alpha(glow.a * h)
    } else if kind == RowIconKind::Neutral && active {
        glow
    } else {
        glow.with_alpha(0.0)
    };
    let animated_icon_size = icon_size + if enabled { 0.85 * h } else { 0.0 };
    let content = container(icon(icon_bytes, animated_icon_size, c(fg)))
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill);
    let btn = button(content)
        .width(diameter)
        .height(diameter)
        .padding(0)
        .on_press_maybe(if enabled { on_press } else { None })
        .style(move |_, _| button::Style {
            background: Some(Background::Color(c(bg))),
            text_color: c(fg),
            border: Border {
                color: c(border_color),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(shadow_color),
                offset: iced::Vector::new(0.0, -1.2 * h),
                blur_radius: 9.0 * h,
            },
            snap: true,
        });
    if enabled {
        mouse_area(btn)
            .on_enter(Message::AnimHover { id: anim_id.clone(), on: true })
            .on_exit(Message::AnimHover { id: anim_id, on: false })
            .into()
    } else {
        btn.into()
    }
}

/// Rounded playlist/queue album thumbnail with an optional active play/pause
/// badge overlaid on the cover (never replacing the artwork with a stray icon).
pub fn playlist_cover<'a>(
    app: &'a App,
    track_id: &str,
    size: f32,
    glass: bool,
    is_current: bool,
    is_playing: bool,
) -> Element<'a, Message> {
    let art = track_art(app, track_id, size, glass);
    if !is_current {
        return art;
    }
    let t = app.tokens;
    let g = t.glass;
    let (accent, contrast) = if glass {
        (g.accent, g.accent_contrast)
    } else {
        (t.border_bright, t.invert_text)
    };
    let badge_size = (size * 0.44).max(14.0);
    let badge = container(icon(
        if is_playing {
            icons::PAUSE_FILLED
        } else {
            icons::PLAY_FILLED
        },
        badge_size * 0.56,
        c(contrast),
    ))
    .width(badge_size)
    .height(badge_size)
    .center_x(Length::Fixed(badge_size))
    .center_y(Length::Fixed(badge_size))
    .style(move |_| container::Style {
        background: Some(Background::Color(c(accent))),
        border: Border {
            color: c(if glass {
                g.border_strong
            } else {
                t.border
            }),
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: c(if glass {
                g.accent_glow
            } else {
                Rgba::rgba(0, 0, 0, 0.0)
            }),
            offset: iced::Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        ..Default::default()
    });
    let overlay = container(
        column![
            space().height(Fill),
            row![space().width(Fill), badge]
                .width(Fill)
                .align_y(Alignment::End),
        ]
        .width(Fill)
        .height(Fill),
    )
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .padding(2.0);
    stack(vec![art, overlay.into()])
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

pub fn track_art<'a>(app: &App, track_id: &str, size: f32, glass: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let radius = if glass { 9.0_f32 } else { 8.0_f32 };
    let inner: Element<'a, Message> = if let Some(handle) = app.thumbnails.get(track_id) {
        image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        let (bg, fg) = if glass {
            (t.glass.input, t.glass.accent)
        } else {
            (t.input, t.text_muted)
        };
        container(icon(icons::MUSIC, size * 0.5, c(fg)))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(bg))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius.into(),
                },
                ..Default::default()
            })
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
                    radius: 9.0.into(),
                },
                shadow: Shadow {
                    color: c(t.glass.highlight),
                    offset: iced::Vector::new(0.0, 1.0),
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

pub fn add_to_playlist_button<'a>(
    app: &'a App,
    track_id: &str,
    compact: bool,
    _glass: bool,
) -> Element<'a, Message> {
    let t = app.tokens;
    let active = app.add_menu_track.as_deref() == Some(track_id);
    if compact {
        return circular_action_button(
            app,
            format!("add-menu-{track_id}"),
            icons::PLUS,
            13.5,
            RowIconKind::Neutral,
            active,
            true,
            Some(Message::AddMenuToggle(track_id.to_string())),
        );
    }
    button(
        iced::widget::text("[ +PL ]")
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if active { t.text_bright } else { t.text_muted })),
    )
    .padding(iced::Padding {
        top: 4.0,
        right: 8.0,
        bottom: 4.0,
        left: 8.0,
    })
    .on_press(Message::AddMenuToggle(track_id.to_string()))
    .style(move |_, status| btn_style(t, UiMode::Terminal, ButtonKind::Subtle, status))
    .into()
}

pub fn add_to_playlist_panel<'a>(app: &'a App, track_id: &str) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let mut list: iced::widget::Column<'_, Message> = column(Vec::new()).spacing(2).width(Fill);
    if app.playlists.is_empty() {
        list = list.push(
            iced::widget::text("No playlists yet.")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass {
                    t.glass.text_muted
                } else {
                    t.text_muted
                }))
        );
    }
    for playlist in &app.playlists {
        let count = playlist
            .track_ids
            .iter()
            .filter(|id| *id == track_id)
            .count();
        let suffix = if count > 0 {
            format!("[In playlist ×{count}]")
        } else {
            "[+]".to_string()
        };
        let text_color = if glass { t.glass.text } else { t.text };
        let item: Element<'_, Message> = button(
            row![
                iced::widget::text(playlist.name.clone())
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(text_color))
                    .wrapping(iced::widget::text::Wrapping::None),
                space().width(Fill),
                iced::widget::text(suffix)
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { t.glass.accent } else { t.border_bright })),
            ]
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding(iced::Padding {
            top: 2.0,
            right: 6.0,
            bottom: 2.0,
            left: 6.0,
        })
        .on_press(Message::AddTrackToPlaylist {
            playlist_id: playlist.id.clone(),
            track_id: track_id.to_string(),
        })
        .style(move |_: &iced::Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(Background::Color(c(if glass {
                        t.glass.row_hover
                    } else {
                        t.hover
                    })))
                } else {
                    None
                },
                text_color: c(text_color),
                border: Border {
                    color: if hovered {
                        c(if glass { t.glass.border } else { t.border })
                    } else {
                        Color::TRANSPARENT
                    },
                    width: 1.0,
                    radius: if glass { 8.0.into() } else { 0.0.into() },
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into();
        list = list.push(item);
    }
    let input = text_input("New playlist name...", &app.add_menu_new_name).id("aurora-add-menu-new")
        .on_input(Message::AddMenuNewNameChanged)
        .on_submit(Message::CreatePlaylistAndAdd(track_id.to_string()))
        .padding(iced::Padding {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        })
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .style(input_style(t, app.settings.ui_mode, glass, !glass));
    let add_btn = button(
        iced::widget::text("[+]")
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text } else { t.text_bright })),
    )
    .padding(iced::Padding {
        top: 4.0,
        right: 8.0,
        bottom: 4.0,
        left: 8.0,
    })
    .on_press(Message::CreatePlaylistAndAdd(track_id.to_string()))
    .style(move |_, status| btn_style(t, app.settings.ui_mode, ButtonKind::Pill, status));

    let panel_col = column![
        iced::widget::text("Add to Playlist")
            .size(t.xs())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text } else { t.text_bright })),
        container(list).max_height(180).clip(true),
        row![input.width(Fill), add_btn]
            .spacing(4)
            .align_y(Alignment::Center)
            .width(Fill),
    ]
    .spacing(6)
    .width(Length::Fixed(t.s(16.0)));
    let panel = container(panel_col)
    .padding(10)
    .width(Length::Fixed(t.s(16.0)))
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass {
            t.glass.surface_solid
        } else {
            t.panel
        }))),
        border: Border {
            color: c(if glass {
                t.glass.border_strong
            } else {
                t.border_bright
            }),
            width: 1.0,
            radius: if glass { 16.0.into() } else { 0.0.into() },
        },
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.35),
            offset: iced::Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        ..Default::default()
    });

    container(panel)
        .width(Fill)
        .align_x(Alignment::End)
        .padding(iced::Padding {
            top: 4.0,
            right: 0.0,
            bottom: 4.0,
            left: 0.0,
        })
        .into()
}

pub fn with_context_menu<'a>(element: Element<'a, Message>, track_id: &str, source: ContextSource, playlist_id: Option<String>) -> Element<'a, Message> {
    iced::widget::mouse_area(element).on_right_press(Message::OpenContextMenu { track_id: track_id.to_string(), source, playlist_id }).into()
}
