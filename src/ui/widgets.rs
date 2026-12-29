use iced::widget::{button, column, container, image, mouse_area, row, space, stack, text_input};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Length, Padding, Shadow,
};

use crate::icons;
use crate::state::{App, ContextSource, Message};
use crate::theme::{Rgba, Tokens, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, regular, txt, ui_regular, ui_weight, weight,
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


pub fn anim_hover_key(id: &str) -> String {
    format!("hover:{id}")
}

pub fn anim_active_key(id: &str) -> String {
    format!("active:{id}")
}

pub fn anim_state_key(id: &str) -> String {
    format!("state:{id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimButtonKind {
    Primary,
    Segment,
    Pill,
    Subtle,
    Ghost,
    Danger,
    Card,
}

#[derive(Debug, Clone, Copy)]
pub struct AnimLook {
    pub fg: Rgba,
    pub hover: f32,
    pub active: f32,
}

#[derive(Debug, Clone, Copy)]
struct AnimPalette {
    bg: Rgba,
    border: Rgba,
    fg: Rgba,
    border_width: f32,
    shadow_color: Rgba,
    shadow_y: f32,
    shadow_blur: f32,
}

fn anim_palette(
    t: Tokens,
    glass: bool,
    kind: AnimButtonKind,
    active: f32,
    hover: f32,
    pressed: bool,
) -> AnimPalette {
    let a = active.clamp(0.0, 1.0);
    let h = hover.clamp(0.0, 1.0);
    if glass {
        let g = t.glass;
        let white = Rgba::rgb(255, 255, 255);
        let danger_fg = if t.dark {
            t.danger.mix(g.text_bright, 0.28)
        } else {
            t.danger
        };
        let (bg, border, fg, border_width, glow, glow_strength, lift) = match kind {
            AnimButtonKind::Primary => {
                let bg = g.accent.mix(white, 0.14 * h);
                let border = g.accent.mix(t.accent_secondary, 0.35 + 0.45 * h);
                (
                    bg,
                    border,
                    g.accent_contrast,
                    1.0,
                    g.accent_glow,
                    0.65 + 0.35 * h,
                    5.0 + 2.0 * h,
                )
            }
            AnimButtonKind::Segment => {
                let base_bg = g.row;
                let active_bg = g.accent;
                let bg = base_bg.mix(active_bg, a);
                let hover_bg_active = g.accent.mix(white, 0.14);
                let hover_bg_idle = g.row_hover;
                let bg = bg.mix(hover_bg_active.mix(hover_bg_idle, 1.0 - a), h);
                let border = g.border.mix(g.accent, a);
                let border = border.mix(g.accent.mix(t.accent_secondary, 0.5), h);
                let fg = g.text_muted.mix(g.accent_contrast, a);
                let hover_fg = g.text_bright.mix(g.accent_contrast, a);
                let fg = fg.mix(hover_fg, h);
                (
                    bg,
                    border,
                    fg,
                    1.0,
                    g.accent_glow,
                    0.75 * a.max(h),
                    1.6 * h,
                )
            }
            AnimButtonKind::Pill | AnimButtonKind::Subtle => {
                let active_bg = g.accent_soft;
                let hover_bg = active_bg.mix(g.accent, 0.08 * h);
                let target_bg = g.row.mix(active_bg, a);
                let bg = if a > 0.01 {
                    target_bg.mix(hover_bg, h)
                } else {
                    target_bg.mix(g.row_hover.mix(active_bg, 0.35), h)
                };
                let border = g.border.mix(g.accent, a.max(h));
                let fg = g.text.mix(g.accent, a);
                let fg = fg.mix(g.accent.mix(g.text_bright, 0.12), h);
                (
                    bg,
                    border,
                    fg,
                    1.0,
                    g.accent_glow,
                    0.86 * h + 0.45 * a,
                    1.2 * h,
                )
            }
            AnimButtonKind::Ghost => {
                let bg = Rgba::rgba(g.row.r, g.row.g, g.row.b, 0.0)
                    .mix(g.row_hover, h)
                    .mix(g.accent_soft, a * 0.6);
                let border = Rgba::rgba(g.accent.r, g.accent.g, g.accent.b, 0.0)
                    .mix(g.accent.with_alpha(0.62), h.max(a));
                let fg = g.text_muted.mix(g.text_bright, h.max(a));
                (
                    bg,
                    border,
                    fg,
                    if h.max(a) > 0.01 { 1.0 } else { 0.0 },
                    g.accent_glow,
                    0.55 * h + 0.25 * a,
                    1.0 * h,
                )
            }
            AnimButtonKind::Danger => {
                let bg = g
                    .row
                    .with_alpha(0.52)
                    .mix(danger_fg.with_alpha(0.16), h.max(a));
                let border = g
                    .border
                    .with_alpha(0.72)
                    .mix(danger_fg.with_alpha(0.72), h.max(a));
                let fg = g.text_muted.mix(danger_fg, h.max(a));
                (
                    bg,
                    border,
                    fg,
                    1.0,
                    danger_fg.with_alpha(0.24),
                    0.9 * h + 0.35 * a,
                    1.2 * h,
                )
            }
            AnimButtonKind::Card => {
                let bg = g.row.mix(g.accent_soft, a);
                let hover_target = g.row_hover.mix(g.accent_soft, 0.65 + 0.35 * a);
                let bg = bg.mix(hover_target, h);
                let border = g.border.mix(g.accent, a.max(h));
                let fg = g.text.mix(g.text_bright, a.max(h));
                (
                    bg,
                    border,
                    fg,
                    1.0,
                    g.accent_glow,
                    0.72 * h + 0.55 * a,
                    1.6 * h,
                )
            }
        };
        let bg = if pressed { bg.mix(Rgba::rgb(0, 0, 0), 0.07) } else { bg };
        let border = if pressed && kind == AnimButtonKind::Primary {
            t.overlay_rim()
        } else {
            border
        };
        let (shadow_color, shadow_y, shadow_blur) = match kind {
            AnimButtonKind::Primary => (
                glow.with_alpha((glow.a * glow_strength).clamp(0.0, 1.0)),
                if pressed { 4.0 } else { lift },
                if pressed { 14.0 } else { 16.0 + 8.0 * h },
            ),
            _ => {
                let strength = (glow.a * glow_strength).clamp(0.0, 1.0);
                (
                    glow.with_alpha(strength),
                    if pressed { 0.6 } else { -lift },
                    if pressed {
                        4.0
                    } else {
                        (10.0 * h + 12.0 * a).max(0.0)
                    },
                )
            }
        };
        AnimPalette {
            bg,
            border,
            fg,
            border_width,
            shadow_color,
            shadow_y,
            shadow_blur,
        }
    } else {
        let bright = t.text_bright;
        let muted = t.text_muted;
        let (bg, border, fg, border_width) = match kind {
            AnimButtonKind::Primary => {
                let bg = t.input.mix(t.invert_bg, h);
                let fg = bright.mix(t.invert_text, h);
                (
                    bg,
                    t.border_bright,
                    fg,
                    if h > 0.02 { 1.0 } else { 1.0 },
                )
            }
            AnimButtonKind::Segment => {
                let bg = t.panel.mix(t.invert_bg, a);
                let bg = if h > 0.0 && a < 0.99 {
                    bg.mix(t.hover, h * (1.0 - a))
                } else {
                    bg
                };
                let border = t.border.mix(t.border_bright, a.max(h));
                let fg = muted.mix(t.invert_text, a);
                let fg = fg.mix(bright.mix(t.invert_text, a), h);
                (bg, border, fg, 1.0)
            }
            AnimButtonKind::Pill | AnimButtonKind::Subtle | AnimButtonKind::Card => {
                let base_bg = if kind == AnimButtonKind::Card { t.panel } else { t.panel };
                let bg = base_bg.mix(t.hover, a.max(h).min(0.88));
                let border = t.border.mix(t.border_bright, a.max(h));
                let base_fg = if kind == AnimButtonKind::Card { t.text } else { muted };
                let fg = base_fg.mix(bright, h.max(a));
                (bg, border, fg, 1.0)
            }
            AnimButtonKind::Ghost => {
                let bg = Rgba::rgba(t.panel.r, t.panel.g, t.panel.b, 0.0).mix(t.hover, h);
                let border = Rgba::rgba(t.border.r, t.border.g, t.border.b, 0.0)
                    .mix(t.border, h.max(a));
                let fg = muted.mix(bright, h.max(a));
                (bg, border, fg, if h.max(a) > 0.01 { 1.0 } else { 0.0 })
            }
            AnimButtonKind::Danger => {
                let bg = t.panel.mix(t.danger.with_alpha(0.22), h);
                let border = t.border.mix(t.danger, h.max(a));
                let fg = t.danger.mix(t.danger.mix(bright, 0.25), h);
                (bg, border, fg, 1.0)
            }
        };
        let bg = if pressed { bg.mix(t.bg, 0.18) } else { bg };
        AnimPalette {
            bg,
            border,
            fg,
            border_width,
            shadow_color: Rgba::rgba(0, 0, 0, 0.0),
            shadow_y: 0.0,
            shadow_blur: 0.0,
        }
    }
}

pub fn anim_button<'a, F>(
    app: &'a App,
    id: &str,
    kind: AnimButtonKind,
    active: bool,
    enabled: bool,
    padding: Padding,
    width: Length,
    height: Length,
    radius: f32,
    on_press: Option<Message>,
    content: F,
) -> Element<'a, Message>
where
    F: FnOnce(AnimLook) -> Element<'a, Message>,
{
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let hover_id = anim_hover_key(id);
    let hover = if enabled {
        app.anim_value(&hover_id).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let active_id = anim_active_key(id);
    let active_t = if app.anim_targets.contains_key(&active_id)
        || app.anim_values.contains_key(&active_id)
    {
        app.anim_value(&active_id).clamp(0.0, 1.0)
    } else if active {
        1.0
    } else {
        0.0
    };
    let look_palette = anim_palette(t, glass, kind, active_t, hover, false);
    let look = AnimLook {
        fg: if enabled {
            look_palette.fg
        } else {
            if glass { t.glass.text_muted.with_alpha(0.35) } else { t.text_dim }
        },
        hover,
        active: active_t,
    };
    let content = content(look);
    let radius_use = if glass { radius } else { 0.0 };
    let btn = button(content)
        .padding(padding)
        .width(width)
        .height(height)
        .on_press_maybe(if enabled { on_press } else { None })
        .style(move |_, status| {
            let pressed = matches!(status, button::Status::Pressed);
            let p = anim_palette(
                t,
                glass,
                kind,
                active_t,
                hover,
                pressed && enabled,
            );
            let (bg, border, fg) = if enabled {
                (p.bg, p.border, p.fg)
            } else {
                (
                    if glass { t.glass.row.with_alpha(0.22) } else { t.panel },
                    if glass { t.glass.border.with_alpha(0.35) } else { t.border },
                    if glass { t.glass.text_muted.with_alpha(0.35) } else { t.text_dim },
                )
            };
            button::Style {
                background: Some(Background::Color(c(bg))),
                text_color: c(fg),
                border: Border {
                    color: c(border),
                    width: if enabled { p.border_width } else { 1.0 },
                    radius: radius_use.into(),
                },
                shadow: Shadow {
                    color: c(if enabled { p.shadow_color } else { Rgba::rgba(0, 0, 0, 0.0) }),
                    offset: iced::Vector::new(0.0, p.shadow_y),
                    blur_radius: if enabled { p.shadow_blur } else { 0.0 },
                },
                snap: true,
            }
        });
    if enabled {
        let enter_id = hover_id.clone();
        let exit_id = hover_id;
        mouse_area(btn)
            .on_enter(Message::AnimHover { id: enter_id, on: true })
            .on_exit(Message::AnimHover { id: exit_id, on: false })
            .into()
    } else {
        btn.into()
    }
}

pub fn anim_pill_button<'a>(
    app: &'a App,
    id: &str,
    label: impl Into<String>,
    kind: AnimButtonKind,
    active: bool,
    enabled: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let label = label.into();
    anim_button(
        app,
        id,
        kind,
        active,
        enabled,
        Padding {
            top: if glass { t.s(0.375) } else { t.s(0.25) },
            right: t.s(0.75),
            bottom: if glass { t.s(0.375) } else { t.s(0.25) },
            left: t.s(0.75),
        },
        Length::Shrink,
        Length::Shrink,
        if glass { 999.0 } else { 0.0 },
        on_press,
        move |look| {
            txt(
                label,
                t.xs(),
                look.fg,
                if matches!(kind, AnimButtonKind::Primary | AnimButtonKind::Segment) {
                    ui_weight(mode, iced::font::Weight::Semibold)
                } else {
                    ui_regular(mode)
                },
            )
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub fn anim_icon_button<'a>(
    app: &'a App,
    id: &str,
    icon_bytes: &'static [u8],
    icon_size: f32,
    diameter: f32,
    kind: AnimButtonKind,
    active: bool,
    enabled: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    anim_button(
        app,
        id,
        kind,
        active,
        enabled,
        Padding::ZERO,
        Length::Fixed(diameter),
        Length::Fixed(diameter),
        if glass { diameter * 0.5 } else { 0.0 },
        on_press,
        move |look| {
            let size = icon_size + if enabled && glass { 0.85 * look.hover } else { 0.0 };
            container(icon(icon_bytes, size, c(look.fg)))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill)
                .into()
        },
    )
}

pub fn anim_toggle_switch<'a>(
    app: &'a App,
    id: &str,
    on: bool,
    msg: Message,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let state_key = anim_state_key(id);
    let progress = if app.anim_targets.contains_key(&state_key) || app.anim_values.contains_key(&state_key) {
        app.anim_value(&state_key).clamp(0.0, 1.0)
    } else if on { 1.0 } else { 0.0 };
    let hover_key = anim_hover_key(id);
    let h = app.anim_value(&hover_key).clamp(0.0, 1.0);
    if glass {
        let height = 24.0_f32;
        let width = 42.0_f32;
        let thumb = 16.0_f32;
        let travel = width - thumb - 6.0;
        let left = 3.0 + travel * progress;
        let bg = g.input.mix(g.accent, progress).mix(g.row_hover, h * 0.35);
        let border = g.border.mix(g.accent, progress.max(h));
        let thumb_color = g.text_muted.mix(g.accent_contrast, progress);
        let glow = g.accent_glow.with_alpha(g.accent_glow.a * (progress * 0.85 + h * 0.15));
        let shadow_y = 2.0 + 2.0 * progress;
        let shadow_blur = 10.0 * progress + 8.0 * h;
        let scale = 1.0 + 0.08 * h;
        let thumb_size = thumb * scale;
        let offset = (thumb - thumb_size) * 0.5;
        let track = container(
            container(space())
                .width(thumb_size)
                .height(thumb_size)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(thumb_color))),
                    border: Border {
                        color: c(g.highlight.with_alpha(0.65)),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.18),
                        offset: iced::Vector::new(0.0, 1.0),
                        blur_radius: 3.0,
                    },
                    ..Default::default()
                }),
        )
        .padding(Padding {
            top: 3.0 + offset,
            right: 0.0,
            bottom: 0.0,
            left: left + offset,
        })
        .width(width)
        .height(height)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(bg))),
            border: Border {
                color: c(border),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(glow),
                offset: iced::Vector::new(0.0, 0.0),
                blur_radius: shadow_blur,
            },
            ..Default::default()
        });
        let btn = button(track)
            .padding(0)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .on_press(msg)
            .style(|_, _| button::Style {
                background: None,
                text_color: Color::TRANSPARENT,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            });
        let _ = (shadow_y, t);
        mouse_area(btn)
            .on_enter(Message::AnimHover { id: hover_key.clone(), on: true })
            .on_exit(Message::AnimHover { id: hover_key, on: false })
            .into()
    } else {
        let height = 20.0_f32;
        let width = 38.0_f32;
        let thumb = 12.0_f32;
        let travel = width - thumb - 4.0;
        let left = 2.0 + travel * progress;
        let bg = t.input.mix(t.invert_bg, progress).mix(t.hover, h * (1.0 - progress));
        let border = t.border.mix(t.border_bright, progress.max(h));
        let thumb_color = t.text_muted.mix(t.invert_text, progress);
        let track = container(
            container(space())
                .width(thumb)
                .height(thumb)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(thumb_color))),
                    border: Border {
                        color: c(t.border_bright),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }),
        )
        .padding(Padding {
            top: 4.0,
            right: 0.0,
            bottom: 0.0,
            left,
        })
        .width(width)
        .height(height)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(bg))),
            border: Border {
                color: c(border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });
        let btn = button(track)
            .padding(0)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .on_press(msg)
            .style(|_, _| button::Style {
                background: None,
                text_color: Color::TRANSPARENT,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            });
        mouse_area(btn)
            .on_enter(Message::AnimHover { id: hover_key.clone(), on: true })
            .on_exit(Message::AnimHover { id: hover_key, on: false })
            .into()
    }
}

pub fn anim_segmented_toggle<'a>(
    app: &'a App,
    id: &str,
    left_label: &'static str,
    left_active: bool,
    left_msg: Message,
    right_label: &'static str,
    right_active: bool,
    right_msg: Message,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let state_key = anim_state_key(id);
    let progress = if app.anim_targets.contains_key(&state_key) || app.anim_values.contains_key(&state_key) {
        app.anim_value(&state_key).clamp(0.0, 1.0)
    } else if right_active && !left_active { 1.0 } else { 0.0 };
    let left_hover_key = anim_hover_key(&format!("{id}-left"));
    let right_hover_key = anim_hover_key(&format!("{id}-right"));
    let hl = app.anim_value(&left_hover_key).clamp(0.0, 1.0);
    let hr = app.anim_value(&right_hover_key).clamp(0.0, 1.0);
    let font_size = if glass { t.s(0.6875) } else { t.s(0.625) };
    let pad_v = if glass { t.s(0.3125) } else { t.s(0.125) };
    let pad_h = if glass { t.s(0.875) } else { t.s(0.5) };
    let seg_w = (font_size * 6.0 + pad_h * 2.0 + 6.0).max(if glass { 102.0 } else { 104.0 });
    let seg_h = font_size * 1.15 + pad_v * 2.0;
    let pad = if glass { 3.0 } else { 0.0 };
    let track_w = seg_w * 2.0 + pad * 2.0;
    let track_h = seg_h + pad * 2.0;
    let thumb_left = pad + progress * seg_w;
    let thumb_bg = if glass {
        g.accent
    } else {
        t.invert_bg
    };
    let thumb_border = if glass {
        g.accent.mix(t.accent_secondary, 0.45)
    } else {
        t.border_bright
    };
    let glow = if glass {
        g.accent_glow.with_alpha(g.accent_glow.a * (0.55 + 0.35 * (hl.max(hr))))
    } else {
        Rgba::rgba(0, 0, 0, 0.0)
    };
    let thumb: Element<'a, Message> = container(space())
        .width(Length::Fixed(seg_w))
        .height(Length::Fixed(seg_h))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(thumb_bg))),
            border: Border {
                color: c(thumb_border),
                width: 1.0,
                radius: if glass { 999.0.into() } else { 0.0.into() },
            },
            shadow: Shadow {
                color: c(glow),
                offset: iced::Vector::new(0.0, 2.0),
                blur_radius: if glass { 10.0 + 4.0 * hl.max(hr) } else { 0.0 },
            },
            ..Default::default()
        })
        .into();
    let (active_fg, muted_fg, bright_fg) = if glass {
        (g.accent_contrast, g.text_muted, g.text_bright)
    } else {
        (t.invert_text, t.text_muted, t.text_bright)
    };
    let left_idle = muted_fg.mix(bright_fg, hl * 0.45);
    let right_idle = muted_fg.mix(bright_fg, hr * 0.45);
    let left_fg = left_idle.mix(active_fg, 1.0 - progress);
    let right_fg = right_idle.mix(active_fg, progress);
    let label_btn = |label: &'static str,
                     fg: Rgba,
                     msg: Message,
                     hover_id: String,
                     hover_on: f32|
     -> Element<'a, Message> {
        let bg = if glass {
            Rgba::rgba(0, 0, 0, 0.0).mix(g.row_hover, hover_on * 0.22)
        } else {
            Rgba::rgba(0, 0, 0, 0.0).mix(t.hover, hover_on * 0.35)
        };
        let btn = button(txt(label, font_size, fg, ui_regular(mode)))
            .padding(Padding {
                top: pad_v,
                right: pad_h,
                bottom: pad_v,
                left: pad_h,
            })
            .width(Length::Fixed(seg_w))
            .height(Length::Fixed(seg_h))
            .on_press(msg)
            .style(move |_, _| button::Style {
                background: Some(Background::Color(c(bg))),
                text_color: c(fg),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                shadow: Shadow::default(),
                snap: true,
            });
        mouse_area(btn)
            .on_enter(Message::AnimHover { id: hover_id.clone(), on: true })
            .on_exit(Message::AnimHover { id: hover_id, on: false })
            .into()
    };
    let left = label_btn(left_label, left_fg, left_msg, left_hover_key, hl);
    let right = label_btn(right_label, right_fg, right_msg, right_hover_key, hr);
    let track_bg = if glass {
        g.row.mix(g.row_hover, hl.max(hr) * 0.2)
    } else {
        t.panel
    };
    let track_border = if glass {
        g.border.mix(g.accent, hl.max(hr) * 0.35)
    } else {
        t.border
    };
    let base = row![left, right]
        .spacing(0.0)
        .align_y(Alignment::Center)
        .width(Length::Fixed(track_w))
        .height(Length::Fixed(track_h));
    let thumb_layer = container(
        row![space().width(Length::Fixed(thumb_left)), thumb]
            .width(Length::Fixed(track_w))
            .height(Length::Fixed(track_h))
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(track_w))
    .height(Length::Fixed(track_h));
    let base_el: Element<'a, Message> = base.into();
    let thumb_el: Element<'a, Message> = thumb_layer.into();
    let track = container(
        stack(vec![thumb_el, base_el])
            .width(Length::Fixed(track_w))
            .height(Length::Fixed(track_h)),
    )
    .padding(0)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(track_bg))),
        border: Border {
            color: c(track_border),
            width: 1.0,
            radius: if glass { 999.0.into() } else { 0.0.into() },
        },
        ..Default::default()
    });
    let _ = (left_active, right_active, pad_v);
    track.into()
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
        let hover = if enabled {
            app.anim_value(&anim_id).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let base_fg = if kind == RowIconKind::Danger { t.danger } else { t.text_muted };
        let fg = if !enabled {
            t.text_dim
        } else if kind == RowIconKind::Danger {
            base_fg.mix(t.danger.mix(t.text_bright, 0.25), hover)
        } else {
            base_fg.mix(t.text_bright, hover)
        };
        let bg = if !enabled {
            t.panel
        } else if kind == RowIconKind::Danger && hover > 0.0 {
            t.panel.mix(t.danger.with_alpha(0.22), hover)
        } else {
            t.panel.mix(t.hover, hover)
        };
        let border = if !enabled {
            t.border
        } else if kind == RowIconKind::Danger {
            t.border.mix(t.danger, hover)
        } else {
            t.border.mix(t.border_bright, hover)
        };
        let btn = button(icon(icon_bytes, icon_size, c(fg)))
            .width(diameter)
            .height(diameter)
            .padding(6)
            .on_press_maybe(if enabled { on_press } else { None })
            .style(move |_, _| button::Style {
                background: Some(Background::Color(c(bg))),
                text_color: c(fg),
                border: Border {
                    color: c(border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            });
        return if enabled {
            mouse_area(btn)
                .on_enter(Message::AnimHover { id: anim_id.clone(), on: true })
                .on_exit(Message::AnimHover { id: anim_id, on: false })
                .into()
        } else {
            btn.into()
        };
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
    anim_pill_button(
        app,
        &format!("add-menu-wide-{track_id}"),
        "[ +PL ]",
        AnimButtonKind::Subtle,
        active,
        true,
        Some(Message::AddMenuToggle(track_id.to_string())),
    )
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
        let playlist_name = playlist.name.clone();
        let item: Element<'_, Message> = anim_button(
            app,
            &format!("add-panel-{}-{}", playlist.id, track_id),
            AnimButtonKind::Subtle,
            false,
            true,
            iced::Padding { top: 2.0, right: 6.0, bottom: 2.0, left: 6.0 },
            Fill,
            Length::Shrink,
            if glass { 8.0 } else { 0.0 },
            Some(Message::AddTrackToPlaylist {
                playlist_id: playlist.id.clone(),
                track_id: track_id.to_string(),
            }),
            move |look| {
                row![
                    iced::widget::text(playlist_name.clone())
                        .size(t.xs())
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(look.fg))
                        .wrapping(iced::widget::text::Wrapping::None),
                    space().width(Fill),
                    iced::widget::text(suffix.clone())
                        .size(10.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(look.fg)),
                ]
                .align_y(Alignment::Center)
                .into()
            },
        );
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
    let add_btn = anim_pill_button(
        app,
        &format!("add-panel-create-{track_id}"),
        "[+]",
        AnimButtonKind::Primary,
        false,
        true,
        Some(Message::CreatePlaylistAndAdd(track_id.to_string())),
    );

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
