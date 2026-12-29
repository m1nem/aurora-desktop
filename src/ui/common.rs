use iced::widget::svg::Handle as SvgHandle;
use iced::widget::{
    Space, button, column, container, image, scrollable, slider, space, stack, svg, text, text_input,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Font, Length, Shadow, Theme,
    Vector,
};

use crate::icons;
use crate::state::Message;
use crate::theme::{Rgba, Tokens, UiMode};

pub const FONT_NAME: &str = "JetBrainsMonoNL Nerd Font";
pub const SANS_FONT_NAME: &str = "Liberation Sans";

pub fn regular() -> Font {
    Font::with_name(FONT_NAME)
}

pub fn weight(weight: iced::font::Weight) -> Font {
    Font {
        weight,
        ..Font::with_name(FONT_NAME)
    }
}

pub fn sans() -> Font {
    Font::with_name(SANS_FONT_NAME)
}

pub fn sans_weight(weight: iced::font::Weight) -> Font {
    Font {
        weight,
        ..Font::with_name(SANS_FONT_NAME)
    }
}

/// Clean sans-serif UI font in Glass mode, monospace in Terminal mode.
pub fn ui_regular(mode: UiMode) -> Font {
    match mode {
        UiMode::Glass => sans(),
        UiMode::Terminal => regular(),
    }
}

pub fn ui_weight(mode: UiMode, weight: iced::font::Weight) -> Font {
    match mode {
        UiMode::Glass => sans_weight(weight),
        UiMode::Terminal => super::common::weight(weight),
    }
}

pub fn c(rgba: Rgba) -> Color {
    rgba.into_color()
}

pub fn glass(t: Tokens) -> bool {
    t_is_glass(t)
}

fn t_is_glass(t: Tokens) -> bool {
    // Tokens themselves are mode-agnostic; callers pass mode explicitly for
    // structural glass rules. This helper is kept for readability.
    let _ = t;
    true
}

pub fn pad(top: f32, right: f32, bottom: f32, left: f32) -> iced::Padding {
    iced::Padding {
        top,
        right,
        bottom,
        left,
    }
}

pub fn icon(bytes: &'static [u8], size: f32, color: Color) -> Element<'static, Message> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<usize, SvgHandle>>> = OnceLock::new();
    let key = bytes.as_ptr() as usize;
    let handle = { let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new())); let mut g = cache.lock().unwrap_or_else(|e| e.into_inner()); g.entry(key).or_insert_with(|| SvgHandle::from_memory(bytes)).clone() };
    svg(handle).width(Length::Fixed(size)).height(Length::Fixed(size)).style(move |_: &Theme, _| svg::Style { color: Some(color) }).into()
}

pub fn logo_mark(t: Tokens, size: f32, color: Rgba) -> Element<'static, Message> {
    icon(icons::LOGO_MARK_SVG, size, c(color))
}

pub fn logo_tile(size: f32) -> Element<'static, Message> {
    svg(SvgHandle::from_memory(icons::LOGO_TILE_SVG))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

pub fn txt<'a>(
    value: impl Into<String>,
    size: f32,
    color: Rgba,
    font: Font,
) -> Element<'a, Message> {
    text(value.into())
        .size(size)
        .font(font)
        .color(c(color))
        .into()
}

pub fn truncate<'a>(
    value: impl Into<String>,
    size: f32,
    color: Rgba,
    font: Font,
    width: f32,
) -> Element<'a, Message> {
    container(txt(value, size, color, font))
        .width(Length::Fixed(width))
        .clip(true)
        .into()
}

pub fn panel_style(t: Tokens, mode: UiMode, hero: bool) -> container::Style {
    match mode {
        UiMode::Glass => {
            let mut style = container::Style {
                text_color: Some(c(t.glass.text)),
                background: Some(Background::Color(c(t.glass.surface))),
                border: Border {
                    color: c(t.glass.border),
                    width: 1.0,
                    radius: 24.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if t.dark { 0.45 } else { 0.14 }),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 22.0,
                },
                snap: true,
            };
            if hero {
                style.background = Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                        iced::gradient::ColorStop {
                            offset: 0.0,
                            color: c(t.glass.surface.mix(t.glass.text, 0.035)),
                        },
                        iced::gradient::ColorStop {
                            offset: 0.55,
                            color: c(t.glass.surface),
                        },
                        iced::gradient::ColorStop {
                            offset: 1.0,
                            color: c(t.glass.surface.mix(t.bg, 0.15)),
                        },
                    ]),
                )));
                style.shadow = Shadow { color: c(t.glass.highlight), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 };
            }
            style
        }
        UiMode::Terminal => container::Style {
            text_color: Some(c(t.text)),
            background: Some(Background::Color(c(t.panel))),
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
    }
}

/// Liquid Glass surface used by floating overlays and the Full Mode header.
pub fn frosted_panel_style(
    t: Tokens,
    mode: UiMode,
    glass_effects: bool,
    radius: f32,
) -> container::Style {
    match mode {
        UiMode::Glass if glass_effects => {
            let tint = if t.dark {
                Rgba::rgba(11, 30, 34, 1.0)
            } else {
                t.bg.mix(t.glass.accent, 0.05)
            };
            let top = tint.mix(t.glass.text, 0.06).with_alpha(if t.dark { 0.52 } else { 0.66 });
            let bottom = t.bg.mix(Rgba::rgba(5, 16, 19, 1.0), 0.45).with_alpha(if t.dark { 0.38 } else { 0.52 });
            container::Style {
                text_color: Some(c(t.glass.text)),
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                        iced::gradient::ColorStop { offset: 0.0, color: c(top) },
                        iced::gradient::ColorStop { offset: 1.0, color: c(bottom) },
                    ]),
                ))),
                border: Border {
                    color: c(Rgba::rgba(255, 255, 255, if t.dark { 0.24 } else { 0.58 })),
                    width: 1.0,
                    radius: radius.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if t.dark { 0.52 } else { 0.22 }),
                    offset: Vector::new(0.0, 18.0),
                    blur_radius: 46.0,
                },
                snap: true,
            }
        }
        UiMode::Glass => container::Style {
            text_color: Some(c(t.glass.text)),
            background: Some(Background::Color(c(t.glass.modal))),
            border: Border {
                color: c(t.glass.modal_border),
                width: 1.0,
                radius: radius.into(),
            },
            shadow: Shadow {
                color: c(t.glass.shadow),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 28.0,
            },
            snap: true,
        },
        UiMode::Terminal => container::Style {
            text_color: Some(c(t.text)),
            background: Some(Background::Color(c(t.panel))),
            border: Border {
                color: c(t.border_bright),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
    }
}

/// Panel-scoped frosted Liquid Glass surface.
///
/// The live app stays visible and crisp behind a subtle dim scrim; only the
/// interior of this rounded popup/drawer receives the pre-blurred backdrop
/// snapshot and translucent cool-teal tint. `Glass Effects` OFF falls back to
/// an opaque matte panel and Terminal mode to a flat bordered panel.
pub fn frosted_surface<'a>(
    app: &'a crate::state::App,
    content: Element<'a, Message>,
    radius: f32,
    padding: iced::Padding,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass_effects = mode == UiMode::Glass && app.settings.glass_effects;
    if !glass_effects {
        return container(content)
            .padding(padding)
            .style(move |_| frosted_panel_style(t, mode, false, radius))
            .into();
    }
    let base: Element<'a, Message> = container(content).padding(padding).into();
    let snapshot = app
        .glass_snapshot
        .clone()
        .unwrap_or_else(|| app.aurora_backdrop.clone());
    let snapshot_layer: Element<'a, Message> = image(snapshot)
        .width(Fill)
        .height(Fill)
        .content_fit(ContentFit::Cover)
        .border_radius(radius)
        .into();
    let tint_layer: Element<'a, Message> = container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_| {
            let tint = if t.dark {
                Rgba::rgba(11, 30, 34, 1.0)
            } else {
                t.bg.mix(t.glass.accent, 0.05)
            };
            let top = tint.mix(t.glass.text, 0.06).with_alpha(if t.dark { 0.50 } else { 0.62 });
            let bottom = t
                .bg
                .mix(Rgba::rgba(5, 16, 19, 1.0), 0.45)
                .with_alpha(if t.dark { 0.36 } else { 0.50 });
            container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                        iced::gradient::ColorStop { offset: 0.0, color: c(top) },
                        iced::gradient::ColorStop { offset: 1.0, color: c(bottom) },
                    ]),
                ))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        })
        .into();
    let surface = stack(vec![base])
        .push_under(tint_layer)
        .push_under(snapshot_layer);
    container(surface)
        .padding(1.0)
        .style(move |_| container::Style {
            text_color: Some(c(t.glass.text)),
            background: Some(Background::Color(Color::TRANSPARENT)),
            border: Border {
                color: c(Rgba::rgba(255, 255, 255, if t.dark { 0.24 } else { 0.58 })),
                width: 1.0,
                radius: radius.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, if t.dark { 0.52 } else { 0.22 }),
                offset: Vector::new(0.0, 18.0),
                blur_radius: 46.0,
            },
            snap: true,
        })
        .into()
}

pub fn row_card_style(t: Tokens, mode: UiMode, active: bool) -> container::Style {
    match mode {
        UiMode::Glass => container::Style {
            text_color: Some(c(t.glass.text)),
            background: Some(Background::Color(c(if active {
                t.glass.row_hover.mix(t.glass.accent, 0.10)
            } else {
                t.glass.row
            }))),
            border: Border {
                color: c(if active {
                    t.glass.accent.with_alpha(0.45)
                } else {
                    t.glass.border
                }),
                width: 1.0,
                radius: 16.0.into(),
            },
            shadow: Shadow {
                color: c(if active {
                    t.glass.accent.with_alpha(0.12)
                } else {
                    t.glass.highlight
                }),
                offset: Vector::new(0.0, if active { 0.0 } else { 1.0 }),
                blur_radius: if active { 10.0 } else { 0.0 },
            },
            snap: true,
        },
        UiMode::Terminal => container::Style {
            text_color: Some(c(t.text)),
            background: Some(Background::Color(c(if active { t.hover } else { t.panel }))),
            border: Border {
                color: c(if active { t.border_bright } else { t.border }),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
    }
}

pub fn card_style(t: Tokens, mode: UiMode, active: bool) -> container::Style {
    match mode {
        UiMode::Glass => container::Style {
            text_color: Some(c(t.glass.text)),
            background: Some(Background::Color(c(if active {
                t.glass.accent_soft
            } else {
                t.glass.row
            }))),
            border: Border {
                color: c(if active {
                    t.glass.accent
                } else {
                    t.glass.border
                }),
                width: 1.0,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: if active {
                    c(t.glass.accent_glow)
                } else {
                    c(t.glass.highlight)
                },
                offset: Vector::new(0.0, if active { 0.0 } else { 1.0 }),
                blur_radius: if active { 14.0 } else { 0.0 },
            },
            snap: true,
        },
        UiMode::Terminal => container::Style {
            text_color: Some(c(t.text)),
            background: Some(Background::Color(c(if active { t.hover } else { t.panel }))),
            border: Border {
                color: c(if active { t.border_bright } else { t.border }),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
    }
}

pub fn button_style_terminal(
    t: Tokens,
    variant: ButtonKind,
    status: button::Status,
) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let (bg, fg, border): (Option<Background>, Color, Color) = match variant {
        ButtonKind::Primary | ButtonKind::PillPrimary => {
            if hovered {
                (
                    Some(Background::Color(c(t.invert_bg))),
                    c(t.invert_text),
                    c(t.border_bright),
                )
            } else {
                (
                    Some(Background::Color(c(t.input))),
                    c(t.text_bright),
                    c(t.border_bright),
                )
            }
        }
        ButtonKind::Pill => {
            if hovered {
                (
                    Some(Background::Color(c(t.hover))),
                    c(t.text_bright),
                    c(t.border_bright),
                )
            } else {
                (None, c(t.text_muted), c(t.border))
            }
        }
        ButtonKind::Subtle => {
            if hovered {
                (None, c(t.text_bright), c(t.border_bright))
            } else {
                (None, c(t.text_muted), c(t.border))
            }
        }
        ButtonKind::Ghost => {
            if hovered {
                (None, c(t.text_bright), c(t.border))
            } else {
                (None, c(t.text_muted), Color::TRANSPARENT)
            }
        }
        ButtonKind::Danger => {
            if hovered {
                (
                    Some(Background::Color(Color::from_rgb8(220, 38, 38))),
                    Color::BLACK,
                    Color::from_rgb8(239, 68, 68),
                )
            } else {
                (
                    None,
                    Color::from_rgb8(248, 113, 113),
                    Color::from_rgb8(127, 29, 29),
                )
            }
        }
        ButtonKind::Glass => {
            if hovered {
                (None, c(t.text_bright), c(t.border_bright))
            } else {
                (Some(Background::Color(c(t.panel))), c(t.text), c(t.border))
            }
        }
    };
    button::Style {
        background: bg,
        text_color: fg,
        border: Border {
            color: border,
            width: if matches!(variant, ButtonKind::Ghost) && !hovered {
                0.0
            } else {
                1.0
            },
            radius: 0.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn button_style_glass(
    t: Tokens,
    variant: ButtonKind,
    status: button::Status,
) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    match variant {
        ButtonKind::PillPrimary => button::Style {
            background: Some(Background::Color(c(t.glass.accent))),
            text_color: c(t.glass.accent_contrast),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(t.glass.accent_glow),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 28.0,
            },
            snap: true,
        },
        ButtonKind::Pill | ButtonKind::Glass => button::Style {
            background: Some(Background::Color(c(if hovered {
                t.glass.row_hover
            } else if matches!(variant, ButtonKind::Glass) {
                t.glass.row
            } else {
                t.glass.row
            }))),
            text_color: c(if hovered {
                t.glass.text
            } else if matches!(variant, ButtonKind::Glass) {
                t.glass.text
            } else {
                t.glass.text
            }),
            border: Border {
                color: c(if hovered {
                    t.glass.accent
                } else {
                    t.glass.border_strong
                }),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(t.glass.highlight),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            snap: true,
        },
        ButtonKind::Primary => button::Style {
            background: Some(Background::Color(c(if hovered {
                t.glass.accent_soft
            } else {
                t.glass.accent
            }))),
            text_color: c(t.glass.accent_contrast),
            border: Border {
                color: c(t.glass.accent),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
        ButtonKind::Subtle => button::Style {
            background: Some(Background::Color(c(if hovered {
                t.glass.accent_soft
            } else {
                t.glass.row
            }))),
            text_color: c(if hovered {
                t.glass.text
            } else {
                t.glass.text_muted
            }),
            border: Border {
                color: c(if hovered {
                    t.glass.accent
                } else {
                    t.glass.border
                }),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
        ButtonKind::Ghost => button::Style {
            background: if hovered {
                Some(Background::Color(c(t.glass.row)))
            } else {
                None
            },
            text_color: c(if hovered {
                t.glass.text
            } else {
                t.glass.text_muted
            }),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
        ButtonKind::Danger => button::Style {
            background: Some(Background::Color(if hovered {
                Color::from_rgba8(239, 68, 68, 0.25)
            } else {
                c(t.glass.row)
            })),
            text_color: if hovered {
                Color::from_rgb8(254, 226, 226)
            } else {
                Color::from_rgb8(252, 165, 165)
            },
            border: Border {
                color: if hovered {
                    Color::from_rgb8(248, 113, 113)
                } else {
                    c(t.glass.border)
                },
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Pill,
    PillPrimary,
    Subtle,
    Ghost,
    Danger,
    Glass,
}

pub fn btn_style(
    t: Tokens,
    mode: UiMode,
    variant: ButtonKind,
    status: button::Status,
) -> button::Style {
    match mode {
        UiMode::Glass => button_style_glass(t, variant, status),
        UiMode::Terminal => button_style_terminal(t, variant, status),
    }
}

pub fn glass_toggle<'a>(
    on: bool,
    msg: Message,
    t: Tokens,
) -> Element<'a, Message> {
    let bg = if on { t.glass.accent } else { t.glass.input };
    let border = if on { t.glass.accent } else { t.glass.border };
    let thumb_x = if on { 18.0 } else { 0.0 };
    let thumb_color = if on {
        t.glass.accent_contrast
    } else {
        t.glass.text_muted
    };
    let track = container(
        container(space())
            .width(16)
            .height(16)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(thumb_color))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            }),
    )
    .padding(pad(3.0, 0.0, 0.0, 3.0 + thumb_x))
    .width(42)
    .height(24)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(bg))),
        border: Border {
            color: c(border),
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    });
    button(track)
        .padding(0)
        .on_press(msg)
        .style(|_, _| button::Style {
            background: None,
            text_color: Color::WHITE,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        })
        .into()
}

pub fn terminal_toggle<'a>(on: bool, msg: Message, t: Tokens) -> Element<'a, Message> {
    let label = if on { "[x]" } else { "[ ]" };
    button(txt(label, t.xs(), t.text_bright, regular()))
        .padding([2, 6])
        .on_press(msg)
        .style(move |_, status| button_style_terminal(t, ButtonKind::Subtle, status))
        .into()
}

pub fn input_style(
    t: Tokens,
    mode: UiMode,
    pill: bool,
    terminal: bool,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let glass = mode == UiMode::Glass;
    move |_, status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        match (glass, terminal) {
            (true, false) => text_input::Style {
                background: Background::Color(c(if pill {
                    t.glass.input
                } else {
                    t.glass.input
                })),
                border: Border {
                    color: c(if focused {
                        t.glass.accent
                    } else {
                        t.glass.border
                    }),
                    width: 1.0,
                    radius: if pill { 999.0.into() } else { 12.0.into() },
                },
                icon: c(t.glass.text_muted),
                placeholder: c(t.glass.text_muted),
                value: c(t.glass.text),
                selection: c(t.glass.accent_soft),
            },
            _ => text_input::Style {
                background: Background::Color(c(t.input)),
                border: Border {
                    color: c(if focused {
                        t.border_bright
                    } else {
                        t.border
                    }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                icon: c(t.text_muted),
                placeholder: c(t.text_dim),
                value: c(t.text_bright),
                selection: c(t.selection_bg),
            },
        }
    }
}

pub fn slider_style(t: Tokens, mode: UiMode) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_, _| match mode {
        UiMode::Glass => slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(c(t.glass.accent)),
                    Background::Color(c(t.glass.input)),
                ),
                width: 6.0,
                border: Border {
                    color: c(t.glass.border),
                    width: 1.0,
                    radius: 999.0.into(),
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 6.5 },
                background: Background::Color(c(t.glass.text)),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
        },
        UiMode::Terminal => slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(c(t.border_bright)),
                    Background::Color(c(t.input)),
                ),
                width: 6.0,
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Rectangle {
                    width: 4,
                    border_radius: 0.0.into(),
                },
                background: Background::Color(c(t.text_bright)),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
        },
    }
}

pub fn scroll_style(t: Tokens, mode: UiMode) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_, status| {
        let vertical_disabled = match status {
            scrollable::Status::Active { is_vertical_scrollbar_disabled, .. }
            | scrollable::Status::Hovered { is_vertical_scrollbar_disabled, .. }
            | scrollable::Status::Dragged { is_vertical_scrollbar_disabled, .. } => {
                is_vertical_scrollbar_disabled
            }
        };
        let (rail_bg, border, scroller) = if vertical_disabled {
            (Color::TRANSPARENT, Color::TRANSPARENT, Color::TRANSPARENT)
        } else {
            match mode {
                UiMode::Glass => {
                    let hovered = matches!(status, scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. });
                    (
                        Color::TRANSPARENT,
                        Color::TRANSPARENT,
                        c(t.glass.text_muted.with_alpha(if hovered { 0.62 } else { 0.38 })),
                    )
                }
                UiMode::Terminal => (Color::TRANSPARENT, Color::TRANSPARENT, Color::TRANSPARENT),
            }
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: scrollable::Rail {
                background: Some(Background::Color(rail_bg)),
                border: Border {
                    color: border,
                    width: 0.0,
                    radius: 0.0.into(),
                },
                scroller: scrollable::Scroller {
                    background: Background::Color(scroller),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: if mode == UiMode::Glass { 999.0.into() } else { 0.0.into() },
                    },
                },
            },
            horizontal_rail: scrollable::Rail {
                background: None,
                border: Border::default(),
                scroller: scrollable::Scroller {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                },
            },
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                shadow: Shadow::default(),
                icon: c(t.text_muted),
            },
        }
    }
}

pub fn image_cover(handle: Option<&iced::widget::image::Handle>, size: f32, fallback_color: Color, icon_color: Color) -> Element<'static, Message> {
    match handle {
        Some(handle) => image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .into(),
        None => container(svg(SvgHandle::from_memory(icons::MUSIC))
            .width(Length::Fixed(size * 0.5))
            .height(Length::Fixed(size * 0.5))
            .style(move |_: &Theme, _| svg::Style { color: Some(icon_color) }))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size))
        .style(move |_| container::Style {
            text_color: Some(icon_color),
            background: Some(Background::Color(fallback_color)),
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        })
        .into(),
    }
}

pub fn spacer<'a>() -> Element<'a, Message> {
    space().into()
}

pub fn hspace<'a>(width: f32) -> Element<'a, Message> {
    space().width(width).into()
}

pub fn vspace<'a>(height: f32) -> Element<'a, Message> {
    space().height(height).into()
}

pub fn fill_x<'a>(child: Element<'a, Message>) -> Element<'a, Message> {
    container(child).width(Fill).into()
}

pub fn align_center<'a>() -> Alignment {
    Alignment::Center
}

#[allow(dead_code)]
pub fn fixed<'a>(child: Element<'a, Message>, width: f32, height: f32) -> Element<'a, Message> {
    container(child)
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .into()
}

#[allow(dead_code)]
pub fn unused_space(_: Space) {}


/// Consumes a list of elements into fixed-column rows without requiring Clone.
pub fn chunk_rows<'a>(
    elements: Vec<Element<'a, Message>>,
    per_row: usize,
    spacing: f32,
    fill_missing: bool,
) -> Vec<Element<'a, Message>> {
    let mut rows = Vec::new();
    let mut iter = elements.into_iter().peekable();
    while iter.peek().is_some() {
        let mut cells: Vec<Element<'a, Message>> = Vec::new();
        for _ in 0..per_row {
            if let Some(element) = iter.next() {
                cells.push(element);
            } else if fill_missing {
                cells.push(space().width(Fill).into());
            }
        }
        rows.push(iced::widget::row(cells).spacing(spacing).width(Fill).into());
    }
    rows
}
