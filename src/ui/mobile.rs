//! Mobile-first Android shell rendered with iced.
//!
//! Reuses desktop `Tokens`, `UiMode`, button/panel/slider styles and the shared
//! animation engine so Liquid Glass and Audio Terminal look and move like the
//! desktop app while keeping touch targets and safe areas mobile-friendly.

use std::time::Instant;

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::touch::{Event as TouchEvent, Finger};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, canvas, column, container, image, row, scrollable, slider, space, stack, text,
    text_input,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Event, Fill, FillPortion, Length,
    Point, Rectangle, Shadow, Size, Theme, Vector, gradient,
};

use crate::backend::android_deps::{DepPhase, FFMPEG_NOTE, JS_RUNTIME_NOTE};
use crate::changelog::GITHUB_URL;
use crate::icons;
use crate::plugins::{self, PluginPlatform, PluginType};
use crate::state::{
    App, ContextSource, DownloadStatus, Message, PluginKind, Route, SearchMode, format_duration,
    format_time,
};
use crate::theme::{APP_VERSION, PREVIOUS_APP_VERSION, Rgba, ThemeId, Tokens, UiMode};
use crate::ui::common::{
    ButtonKind, btn_style, c, frosted_surface, icon, panel_style, row_card_style, slider_style,
    ui_regular, ui_weight,
};
use crate::ui::widgets::anim_toggle_switch;

const H_PAD: f32 = 12.0;
const ROW_PAD_H: f32 = 10.0;

// ---------------------------------------------------------------------------
// Small utilities / design helpers
// ---------------------------------------------------------------------------

fn glass_mode(app: &App) -> bool {
    app.settings.ui_mode == UiMode::Glass
}

fn glass_effects(app: &App) -> bool {
    glass_mode(app) && app.settings.glass_effects
}

fn tap(id: impl Into<String>, action: Message) -> Message {
    Message::MobileTap {
        id: id.into(),
        action: Box::new(action),
    }
}

fn blend_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn color_alpha(color: Color, alpha: f32) -> Color {
    Color { a: alpha.clamp(0.0, 1.0), ..color }
}

fn pulse(app: &App, id: &str) -> f32 {
    app.anim_value(&format!("tap:{id}")).clamp(0.0, 1.0)
}

fn anim(app: &App, key: &str) -> f32 {
    app.anim_value(key).clamp(0.0, 1.0)
}

fn cover_fade_opacity(app: &App) -> f32 {
    if !app.settings.animations_enabled {
        return 1.0;
    }
    if !app.anim_targets.contains_key("cover-fade") && !app.anim_values.contains_key("cover-fade") {
        return 1.0;
    }
    let progress = crate::state::ease_out_cubic(app.anim_value("cover-fade").clamp(0.0, 1.0));
    0.28 + 0.72 * progress
}

fn mode_variant(glass: bool, active: bool, primary: bool) -> ButtonKind {
    if glass {
        if active || primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Pill
        }
    } else if active || primary {
        ButtonKind::Primary
    } else {
        ButtonKind::Subtle
    }
}

fn count_text(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count == 1 { singular } else { plural })
}

fn fit_text(value: &str, max_width: f32, font_size: f32, mono: bool) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let char_factor = if mono { 0.62 } else { 0.55 };
    let max_units = ((max_width / (font_size * char_factor)).floor() as f32).max(4.0);
    let unit = |ch: char| if ch.is_ascii() { 1.0 } else { 1.85 };
    let total: f32 = trimmed.chars().map(unit).sum();
    if total <= max_units {
        return trimmed.to_string();
    }
    let budget = (max_units - 3.0).max(1.0);
    let mut used = 0.0;
    let mut out = String::new();
    for ch in trimmed.chars() {
        let w = unit(ch);
        if used + w > budget {
            break;
        }
        used += w;
        out.push(ch);
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out.push_str("...");
    out
}

fn display_title(track: &crate::backend::models::track::Track) -> String {
    let raw = track.title.trim();
    if raw.is_empty() {
        return "Unknown track".to_string();
    }
    if raw.starts_with("device-") && raw.chars().any(|ch| ch.is_ascii_digit()) {
        return "Imported audio".to_string();
    }
    let needs_cleanup = raw.contains('_')
        && !raw.contains(char::is_whitespace)
        || raw.to_ascii_lowercase().starts_with("gemini_generated_media");
    let mut cleaned = if needs_cleanup {
        raw.replace('_', " ")
    } else {
        raw.to_string()
    };
    if let Some(dot) = cleaned.rfind('.') {
        let ext = cleaned[dot + 1..].to_ascii_lowercase();
        if matches!(
            ext.as_str(),
            "mp3" | "wav" | "m4a" | "flac" | "ogg" | "opus" | "aac" | "webm"
        ) {
            cleaned.truncate(dot);
        }
    }
    if needs_cleanup {
        let tokens: Vec<&str> = cleaned.split_whitespace().collect();
        let mut kept = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            let is_trailing_hash = index + 1 == tokens.len()
                && token.len() >= 6
                && token.chars().all(|ch| ch.is_ascii_alphanumeric())
                && token.chars().any(|ch| ch.is_ascii_digit())
                && token.chars().any(|ch| ch.is_ascii_alphabetic());
            if !is_trailing_hash {
                kept.push(*token);
            }
        }
        cleaned = kept.join(" ");
        if let Some(first) = cleaned.chars().next() {
            if first.is_lowercase() {
                let mut chars = cleaned.chars();
                if let Some(ch) = chars.next() {
                    cleaned = ch.to_uppercase().chain(chars).collect();
                }
            }
        }
    }
    if cleaned.trim().is_empty() {
        "Imported audio".to_string()
    } else {
        cleaned.trim().to_string()
    }
}

fn glass_pill(glass: bool, radius: f32) -> f32 {
    if glass { radius } else { 0.0 }
}

fn hairline<'a>(t: Tokens, mode: UiMode) -> Element<'a, Message> {
    let highlight = if mode == UiMode::Glass {
        t.glass.highlight
    } else {
        Rgba::rgba(0, 0, 0, 0.0)
    };
    container(space())
        .width(Fill)
        .height(Length::Fixed(1.0))
        .style(move |_| container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(
                gradient::Linear::new(0.0).add_stops([
                    gradient::ColorStop {
                        offset: 0.0,
                        color: c(highlight.with_alpha(0.0)),
                    },
                    gradient::ColorStop {
                        offset: 0.5,
                        color: c(highlight),
                    },
                    gradient::ColorStop {
                        offset: 1.0,
                        color: c(highlight.with_alpha(0.0)),
                    },
                ]),
            ))),
            ..Default::default()
        })
        .into()
}

fn panel_surface<'a>(
    app: &'a App,
    content: Element<'a, Message>,
    padding: iced::Padding,
    radius: f32,
    hero: bool,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let style = move |_: &Theme| {
        let mut s = panel_style(t, mode, hero && effects);
        if glass {
            let g = t.glass;
            s.text_color = Some(c(g.text));
            s.border.radius = radius.into();
            if hero && effects {
                s.border.color = c(t.overlay_rim().mix(g.border_strong, 0.35));
                s.shadow = Shadow {
                    color: c(g.shadow),
                    offset: Vector::new(0.0, 10.0),
                    blur_radius: 26.0,
                };
            } else {
                s.border.color = c(if hero { g.border_strong } else { g.border });
                s.shadow = Shadow {
                    color: c(g.highlight.with_alpha(0.10)),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 0.0,
                };
            }
        } else {
            s.text_color = Some(c(t.text));
            s.border.radius = 0.0.into();
        }
        s
    };
    if glass && hero && effects {
        container(
            column![
                hairline(t, mode),
                container(content).padding(iced::Padding {
                    top: (padding.top - 1.0).max(0.0),
                    ..padding
                }),
            ]
            .width(Fill),
        )
        .padding(0)
        .width(Fill)
        .style(style)
        .into()
    } else {
        container(content)
            .padding(padding)
            .width(Fill)
            .style(style)
            .into()
    }
}

fn row_style_for(app: &App, id: &str, active: bool) -> container::Style {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let mut s = row_card_style(t, mode, active);
    if glass {
        s.border.radius = 18.0.into();
        if active {
            s.border.color = c(t.glass.accent.with_alpha(0.50));
            s.shadow = Shadow {
                color: c(t.glass.accent_glow.with_alpha(0.55)),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 16.0,
            };
        } else {
            s.border.color = c(t.glass.border);
            s.shadow = Shadow {
                color: c(t.glass.highlight.with_alpha(0.08)),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            };
        }
    } else {
        s.border.radius = 0.0.into();
        s.shadow = Shadow::default();
    }
    if app.mobile_long_press_active.as_deref() == Some(id) {
        let strength = if app.mobile_long_press_armed { 0.55 } else { 0.24 };
        let tint = if glass { t.glass.accent_soft } else { t.hover };
        if let Some(Background::Color(bg)) = s.background {
            s.background = Some(Background::Color(blend_color(bg, c(tint), strength)));
        }
        if glass {
            s.border.color = c(t.glass.accent);
            s.border.width = if app.mobile_long_press_armed { 1.6 } else { 1.0 };
            s.shadow = Shadow {
                color: c(t.glass.accent_glow.with_alpha(if app.mobile_long_press_armed { 0.85 } else { 0.35 })),
                offset: Vector::new(0.0, 2.0),
                blur_radius: if app.mobile_long_press_armed { 20.0 } else { 10.0 },
            };
        } else {
            s.border.color = c(t.border_bright);
        }
    }
    let p = pulse(app, id);
    if p > 0.001 {
        let target = if glass {
            t.glass.accent_soft
        } else {
            t.hover
        };
        if let Some(Background::Color(bg)) = s.background {
            s.background = Some(Background::Color(blend_color(bg, c(target), p * 0.55)));
        }
        if glass {
            s.border.color = blend_color(s.border.color, c(t.glass.accent), p * 0.5);
        }
    }
    s
}

fn mobile_scroll_style(
    t: Tokens,
    mode: UiMode,
) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_, status| {
        let disabled = match status {
            scrollable::Status::Active {
                is_vertical_scrollbar_disabled,
                ..
            }
            | scrollable::Status::Hovered {
                is_vertical_scrollbar_disabled,
                ..
            }
            | scrollable::Status::Dragged {
                is_vertical_scrollbar_disabled,
                ..
            } => is_vertical_scrollbar_disabled,
        };
        let hovered = matches!(
            status,
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
        );
        let scroller = if disabled {
            Color::TRANSPARENT
        } else if mode == UiMode::Glass {
            c(t.glass.text_muted.with_alpha(if hovered { 0.62 } else { 0.34 }))
        } else {
            c(t.border_bright.with_alpha(if hovered { 0.68 } else { 0.38 }))
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: scrollable::Rail {
                background: Some(Background::Color(Color::TRANSPARENT)),
                border: Border::default(),
                scroller: scrollable::Scroller {
                    background: Background::Color(scroller),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: if mode == UiMode::Glass {
                            999.0.into()
                        } else {
                            0.0.into()
                        },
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

fn mscroll<'a>(
    content: impl Into<Element<'a, Message>>,
    t: Tokens,
    mode: UiMode,
) -> scrollable::Scrollable<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::hidden(),
        ))
        .style(mobile_scroll_style(t, mode))
}

fn mscroll_hidden<'a>(
    content: impl Into<Element<'a, Message>>,
    t: Tokens,
    mode: UiMode,
) -> scrollable::Scrollable<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::hidden(),
        ))
        .style(mobile_scroll_style(t, mode))
}

fn mobile_slider_style(
    t: Tokens,
    mode: UiMode,
) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |theme, status| {
        let mut style = slider_style(t, mode)(theme, status);
        if mode == UiMode::Glass {
            style.rail.width = 5.0;
            style.handle.shape = slider::HandleShape::Circle { radius: 8.0 };
            style.handle.background = Background::Color(c(t.glass.text_bright));
            style.handle.border_width = 2.0;
            style.handle.border_color = c(t.glass.accent);
        } else {
            style.rail.width = 4.0;
            style.handle.shape = slider::HandleShape::Rectangle {
                width: 6,
                border_radius: 0.0.into(),
            };
        }
        style
    }
}

// ---------------------------------------------------------------------------
// Buttons / controls sharing desktop styles
// ---------------------------------------------------------------------------

fn m_button<'a>(
    app: &'a App,
    id: &str,
    variant: ButtonKind,
    padding: iced::Padding,
    width: Length,
    height: Length,
    on_press: Option<Message>,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let id_owned = id.to_string();
    let app_tokens = t;
    let app_mode = mode;
    // Precompute pulse; closure needs style computed with tokens/mode only.
    let pulse_value = pulse(app, id);
    let glass = mode == UiMode::Glass;
    button(content)
        .padding(padding)
        .width(width)
        .height(height)
        .on_press_maybe(on_press.map(|msg| tap(id_owned.clone(), msg)))
        .style(move |theme, status| {
            let p = pulse_value.max(if matches!(status, button::Status::Pressed) {
                0.55
            } else {
                0.0
            });
            if matches!(status, button::Status::Disabled) {
                let (bg, fg, border) = if glass {
                    (
                        app_tokens.glass.row.with_alpha(0.26),
                        app_tokens.glass.text_muted.with_alpha(0.45),
                        app_tokens.glass.border.with_alpha(0.45),
                    )
                } else {
                    (app_tokens.panel, app_tokens.text_dim, app_tokens.border)
                };
                return button::Style {
                    background: Some(Background::Color(c(bg))),
                    text_color: c(fg),
                    border: Border {
                        color: c(border),
                        width: 1.0,
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                    },
                    shadow: Shadow::default(),
                    snap: true,
                };
            }
            let mut style = btn_style(app_tokens, app_mode, variant, status);
            if glass && matches!(variant, ButtonKind::Primary | ButtonKind::PillPrimary) {
                style.shadow = Shadow {
                    color: c(app_tokens.glass.accent_glow.with_alpha(0.55 + 0.35 * p)),
                    offset: Vector::new(0.0, 5.0),
                    blur_radius: 18.0 + 10.0 * p,
                };
            }
            if p > 0.001 {
                let hover_color = if glass {
                    c(app_tokens.glass.row_hover)
                } else {
                    c(app_tokens.hover)
                };
                match style.background {
                    Some(Background::Color(color)) => {
                        style.background = Some(Background::Color(blend_color(
                            color,
                            hover_color,
                            p * 0.45,
                        )));
                    }
                    None => {
                        style.background = Some(Background::Color(if glass {
                            c(app_tokens.glass.row_hover.with_alpha(0.75 * p))
                        } else {
                            c(app_tokens.hover.with_alpha(0.75 * p))
                        }));
                    }
                    other => style.background = other,
                }
                style.border.color = blend_color(style.border.color, c(app_tokens.accent), p * 0.6);
                if glass {
                    style.shadow = Shadow {
                        color: c(app_tokens.glass.accent_glow.with_alpha(0.5 * p)),
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 14.0 * p,
                    };
                }
            }
            let _ = theme;
            style
        })
        .into()
}

fn button_text_color(app: &App, variant: ButtonKind, enabled: bool) -> Color {
    let t = app.tokens;
    let glass = glass_mode(app);
    if !enabled {
        return c(if glass {
            t.glass.text_muted.with_alpha(0.55)
        } else {
            t.text_dim
        });
    }
    match (glass, variant) {
        (true, ButtonKind::Primary | ButtonKind::PillPrimary) => c(t.glass.accent_contrast),
        (true, ButtonKind::Danger) => c(if t.dark {
            Rgba::rgb(252, 165, 165)
        } else {
            t.danger
        }),
        (true, _) => c(t.glass.text),
        (false, ButtonKind::Primary | ButtonKind::PillPrimary) => c(t.text_bright),
        (false, ButtonKind::Danger) => c(Rgba::rgb(248, 113, 113)),
        (false, _) => c(t.text_muted),
    }
}

fn action_button<'a>(
    app: &'a App,
    id: &str,
    svg: Option<&'static [u8]>,
    label: impl Into<String>,
    variant: ButtonKind,
    width: Length,
    enabled: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let label = label.into();
    let fg = button_text_color(app, variant, enabled);
    let content: Element<'a, Message> = if let Some(svg) = svg {
        row![
            icon(svg, 15.0, fg),
            text(label)
                .size(if glass { 13.5 } else { 12.5 })
                .font(ui_weight(mode, if matches!(variant, ButtonKind::Primary | ButtonKind::PillPrimary) {
                    iced::font::Weight::Semibold
                } else {
                    iced::font::Weight::Medium
                }))
                .color(fg)
                .wrapping(Wrapping::None),
        ]
        .spacing(7)
        .align_y(Alignment::Center)
        .into()
    } else {
        text(label)
            .size(if glass { 13.5 } else { 12.5 })
            .font(ui_weight(mode, if matches!(variant, ButtonKind::Primary | ButtonKind::PillPrimary) {
                iced::font::Weight::Semibold
            } else {
                iced::font::Weight::Medium
            }))
            .color(fg)
            .wrapping(Wrapping::None)
            .into()
    };
    let is_fill = !matches!(&width, Length::Shrink);
    let content: Element<'a, Message> = if is_fill {
        container(content)
            .center_y(Length::Fixed(44.0))
            .center_x(Fill)
            .width(Fill)
            .into()
    } else {
        container(content)
            .center_y(Length::Fixed(44.0))
            .padding(iced::Padding {
                top: 0.0,
                right: 14.0,
                bottom: 0.0,
                left: 14.0,
            })
            .into()
    };
    m_button(
        app,
        id,
        variant,
        iced::Padding::ZERO,
        width,
        Length::Fixed(44.0),
        if enabled { message } else { None },
        content,
    )
}

fn icon_button<'a>(
    app: &'a App,
    id: &str,
    svg: &'static [u8],
    icon_size: f32,
    diameter: f32,
    variant: ButtonKind,
    enabled: bool,
    active: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let p = pulse(app, id);
    let fg = if !enabled {
        c(if glass {
            t.glass.text_muted.with_alpha(0.45)
        } else {
            t.text_dim
        })
    } else if active {
        match (glass, variant) {
            (true, ButtonKind::Primary | ButtonKind::PillPrimary) => c(t.glass.accent_contrast),
            _ => c(t.accent),
        }
    } else {
        button_text_color(app, variant, true)
    };
    let size = icon_size + if glass && enabled { 1.5 * p } else { 0.0 };
    let content = container(icon(svg, size, fg))
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill);
    m_button(
        app,
        id,
        variant,
        iced::Padding::ZERO,
        Length::Fixed(diameter),
        Length::Fixed(diameter),
        if enabled { message } else { None },
        content.into(),
    )
}

fn card_button<'a>(
    app: &'a App,
    id: &str,
    active: bool,
    padding: iced::Padding,
    on_press: Option<Message>,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let p = pulse(app, id);
    let id_owned = id.to_string();
    button(content)
        .padding(padding)
        .width(Fill)
        .on_press_maybe(on_press.map(|msg| tap(id_owned, msg)))
        .style(move |_, status| {
            let mut cs = row_card_style(t, mode, active);
            if glass {
                cs.border.radius = 18.0.into();
                if active {
                    cs.border.color = c(t.glass.accent.with_alpha(0.55));
                    cs.shadow = Shadow {
                        color: c(t.glass.accent_glow.with_alpha(0.55)),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 18.0,
                    };
                }
            } else {
                cs.border.radius = 0.0.into();
                cs.shadow = Shadow::default();
            }
            let press = p.max(if matches!(status, button::Status::Pressed) {
                0.5
            } else {
                0.0
            });
            if press > 0.001 {
                if let Some(Background::Color(bg)) = cs.background {
                    let tint = if glass { c(t.glass.accent_soft) } else { c(t.hover) };
                    cs.background = Some(Background::Color(blend_color(bg, tint, press * 0.5)));
                }
                if glass {
                    cs.border.color = blend_color(cs.border.color, c(t.glass.accent), press * 0.5);
                }
            }
            button::Style {
                background: cs.background,
                text_color: cs.text_color.unwrap_or_else(|| c(t.text)),
                border: cs.border,
                shadow: cs.shadow,
                snap: true,
            }
        })
        .into()
}

fn field_input_style(
    t: Tokens,
    mode: UiMode,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let glass = mode == UiMode::Glass;
    move |_, _| text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: c(if glass {
            t.glass.text_muted
        } else {
            t.text_muted
        }),
        placeholder: c(if glass {
            t.glass.text_muted
        } else {
            t.text_dim
        }),
        value: c(if glass {
            t.glass.text
        } else {
            t.text_bright
        }),
        selection: c(if glass {
            t.glass.accent_soft
        } else {
            t.selection_bg
        }),
    }
}

fn search_field<'a>(
    app: &'a App,
    id: &'static str,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let mut input = text_input(placeholder, value)
        .id(id)
        .on_input(on_input)
        .padding(iced::Padding {
            top: 11.0,
            right: 8.0,
            bottom: 11.0,
            left: 4.0,
        })
        .size(if glass { 14.5 } else { 14.0 })
        .font(ui_regular(mode))
        .style(field_input_style(t, mode));
    if let Some(message) = on_submit {
        input = input.on_submit(message);
    }
    let icon_color = if glass {
        t.glass.text_muted
    } else {
        t.text_muted
    };
    let inner = row![
        container(icon(icons::SEARCH, 16.0, c(icon_color))).padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 12.0
        }),
        container(input).width(Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);
    container(inner)
        .width(Fill)
        .height(Length::Fixed(46.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass {
                t.glass.input
            } else {
                t.input
            }))),
            border: Border {
                color: c(if glass {
                    t.glass.border
                } else {
                    t.border
                }),
                width: 1.0,
                radius: if glass { 999.0.into() } else { 0.0.into() },
            },
            shadow: if glass {
                Shadow {
                    color: c(t.glass.highlight.with_alpha(0.12)),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 0.0,
                }
            } else {
                Shadow::default()
            },
            ..Default::default()
        })
        .into()
}

// ---------------------------------------------------------------------------
// Ambient background
// ---------------------------------------------------------------------------

fn ambient_background<'a>(app: &'a App, now_playing: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let mut layers: Vec<Element<'a, Message>> = Vec::new();
    layers.push(
        container(space())
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.bg))),
                ..Default::default()
            })
            .into(),
    );
    if glass && effects {
        layers.push(
            image(app.aurora_backdrop.clone())
                .width(Fill)
                .height(Fill)
                .content_fit(ContentFit::Cover)
                .opacity(if now_playing { 1.0 } else { 0.92 })
                .into(),
        );
        let current_id = app.current.as_ref().map(|track| track.id.as_str());
        let ambient = app
            .cover
            .as_ref()
            .or_else(|| current_id.and_then(|id| app.thumbnails.get(id)));
        if let Some(handle) = ambient {
            layers.push(
                image(handle.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(if now_playing { 0.34 } else { 0.18 })
                    .into(),
            );
        }
        let top = t.overlay_tint_top();
        let mid = t.overlay_tint_mid();
        let bottom = t.overlay_tint_bottom();
        let (top_a, mid_a, bottom_a) = if now_playing {
            (0.42, 0.30, 0.58)
        } else {
            (0.62, 0.48, 0.66)
        };
        layers.push(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(
                        gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                            gradient::ColorStop {
                                offset: 0.0,
                                color: c(top.with_alpha(top_a)),
                            },
                            gradient::ColorStop {
                                offset: 0.52,
                                color: c(mid.with_alpha(mid_a)),
                            },
                            gradient::ColorStop {
                                offset: 1.0,
                                color: c(bottom.with_alpha(bottom_a)),
                            },
                        ]),
                    ))),
                    ..Default::default()
                })
                .into(),
        );
    } else if glass {
        // Glass effects off: opaque matte theme surface.
        layers.push(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(
                        gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                            gradient::ColorStop {
                                offset: 0.0,
                                color: c(t.glass.surface_solid.mix(t.bg, 0.35)),
                            },
                            gradient::ColorStop {
                                offset: 1.0,
                                color: c(t.bg),
                            },
                        ]),
                    ))),
                    ..Default::default()
                })
                .into(),
        );
    }
    let theme_pulse = anim(app, "mobile:theme-pulse");
    if theme_pulse > 0.001 {
        layers.push(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(t.glass.accent_soft.with_alpha(
                        if glass { 0.16 } else { 0.10 } * theme_pulse,
                    )))),
                    ..Default::default()
                })
                .into(),
        );
    }
    stack(layers).width(Fill).height(Fill).into()
}

// ---------------------------------------------------------------------------
// Small visual pieces
// ---------------------------------------------------------------------------

fn equalizer_bars<'a>(
    app: &'a App,
    height: f32,
    width: f32,
    gap: f32,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let color = c(if glass { t.glass.accent } else { t.border_bright });
    let level = app.anim_value("mobile:playing").clamp(0.0, 1.0);
    let phase = app.mobile_anim_time;
    let radius: iced::border::Radius = if glass { 999.0.into() } else { 0.0.into() };
    let mut bars: Vec<Element<'a, Message>> = Vec::new();
    for index in 0..4 {
        let wave = ((phase * (8.5 + index as f32 * 1.4) + index as f32 * 1.9).sin() * 0.5 + 0.5)
            .clamp(0.0, 1.0);
        let base = [0.55_f32, 0.95, 0.70, 0.85][index];
        let h = if app.settings.animations_enabled && level > 0.02 {
            (height * (0.18 + 0.82 * base * wave) * (0.35 + 0.65 * level)).max(2.5)
        } else {
            (height * (0.16 + 0.30 * base)).max(2.5)
        };
        bars.push(
            container(space())
                .width(Length::Fixed(width))
                .height(Length::Fixed(h))
                .style(move |_| container::Style {
                    background: Some(Background::Color(color)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius,
                    },
                    ..Default::default()
                })
                .into(),
        );
    }
    container(
        row(bars)
            .spacing(gap)
            .align_y(Alignment::End)
            .height(Length::Fixed(height)),
    )
    .height(Length::Fixed(height))
    .align_y(Alignment::End)
    .into()
}

fn activity_dots<'a>(app: &'a App, size: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let color = c(t.accent);
    let phase = app.mobile_anim_time;
    let radius: iced::border::Radius = if glass { 999.0.into() } else { 0.0.into() };
    let mut dots = Vec::new();
    for i in 0..3 {
        let wave = ((phase * 7.0 - i as f32 * 0.9).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let h = (size * (0.35 + 0.65 * wave)).max(2.0);
        dots.push(
            container(space())
                .width(Length::Fixed((size * 0.22).max(2.0)))
                .height(Length::Fixed(h))
                .style(move |_| container::Style {
                    background: Some(Background::Color(color_alpha(color, 0.55 + 0.45 * wave))),
                    border: Border {
                        radius,
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into(),
        );
    }
    row(dots)
        .spacing(2.0)
        .align_y(Alignment::Center)
        .height(Length::Fixed(size))
        .into()
}

fn activity_bar<'a>(app: &'a App, width: f32, height: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let phase = if app.settings.animations_enabled {
        (app.mobile_anim_time * 0.75) % 1.0
    } else {
        0.35
    };
    let segment = (width * 0.32).max(24.0);
    let left = ((width - segment) * phase).max(0.0);
    let radius: iced::border::Radius = if glass { 999.0.into() } else { 0.0.into() };
    let track_color = c(if glass {
        t.glass.input
    } else {
        t.input
    });
    let fill = c(if glass { t.glass.accent } else { t.border_bright });
    container(
        row![
            space().width(Length::Fixed(left)),
            container(space())
                .width(Length::Fixed(segment))
                .height(Length::Fixed(height))
                .style(move |_| container::Style {
                    background: Some(Background::Color(fill)),
                    border: Border {
                        radius,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            space().width(Fill),
        ]
        .width(Fill)
        .height(Length::Fixed(height)),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(track_color)),
        border: Border {
            color: c(if glass {
                t.glass.border
            } else {
                t.border
            }),
            width: 1.0,
            radius,
        },
        ..Default::default()
    })
    .into()
}

fn art_tile<'a>(app: &'a App, track_id: Option<&str>, size: f32, radius: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let r = glass_pill(glass, radius);
    let handle = track_id.and_then(|id| app.thumbnails.get(id));
    let art_opacity = cover_fade_opacity(app);
    let inner: Element<'a, Message> = if let Some(handle) = handle {
        image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(r)
            .opacity(art_opacity)
            .into()
    } else {
        let (bg1, bg2, fg) = if glass {
            (
                t.glass.accent_soft.mix(t.glass.input, 0.35),
                t.glass.input,
                t.glass.accent,
            )
        } else {
            (t.input, t.input.mix(t.accent, 0.10), t.text_muted)
        };
        container(icon(icons::MUSIC, size * 0.42, c(fg)))
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    gradient::Linear::new(0.65).add_stops([
                        gradient::ColorStop {
                            offset: 0.0,
                            color: c(bg1),
                        },
                        gradient::ColorStop {
                            offset: 1.0,
                            color: c(bg2),
                        },
                    ]),
                ))),
                border: Border {
                    radius: r.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    };
    container(
        container(inner)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .clip(true),
    )
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass {
            t.glass.input
        } else {
            t.input
        }))),
        border: Border {
            color: c(if glass {
                t.glass.border_strong
            } else {
                t.border
            }),
            width: 1.0,
            radius: r.into(),
        },
        shadow: if glass {
            Shadow {
                color: c(t.glass.highlight.with_alpha(0.10)),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            }
        } else {
            Shadow::default()
        },
        ..Default::default()
    })
    .into()
}

fn status_badge<'a>(
    app: &'a App,
    label: String,
    tone: BadgeTone,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let (fg, bg, border) = match tone {
        BadgeTone::Good => {
            if glass {
                (t.glass.accent, t.glass.accent_soft, t.glass.accent.with_alpha(0.35))
            } else {
                (Rgba::rgb(110, 231, 183), t.tag_bg, t.border_bright)
            }
        }
        BadgeTone::Warn => {
            let amber = Rgba::rgb(245, 158, 11);
            (amber, amber.with_alpha(if glass { 0.14 } else { 0.12 }), amber.with_alpha(0.45))
        }
        BadgeTone::Bad => {
            let red = t.danger;
            (red, red.with_alpha(0.12), red.with_alpha(0.45))
        }
        BadgeTone::Muted => {
            if glass {
                (t.glass.text_muted, t.glass.row, t.glass.border)
            } else {
                (t.text_muted, t.panel, t.border)
            }
        }
    };
    container(
        text(label)
            .size(11.0)
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(fg)),
    )
    .padding(if glass { [4, 10] } else { [3, 8] })
    .style(move |_| container::Style {
        background: Some(Background::Color(c(bg))),
        border: Border {
            color: c(border),
            width: 1.0,
            radius: if glass { 999.0.into() } else { 0.0.into() },
        },
        ..Default::default()
    })
    .into()
}

#[derive(Clone, Copy)]
enum BadgeTone {
    Good,
    Warn,
    Bad,
    Muted,
}

fn header_card<'a>(
    app: &'a App,
    title: &str,
    subtitle: String,
    extra: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let title_color = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let heading = if glass {
        title.to_string()
    } else {
        format!("> {}", title.to_uppercase())
    };
    let logo_color = if glass { g.accent } else { t.border_bright };
    let subtitle_text = if glass {
        subtitle
    } else {
        format!("> {}", subtitle.to_uppercase())
    };
    let mut col = column![
        row![
            icon(icons::LOGO_MARK_SVG, if glass { 27.0 } else { 22.0 }, c(logo_color)),
            text(heading)
                .size(if glass { 24.0 } else { 18.0 })
                .font(ui_weight(mode, iced::font::Weight::Bold))
                .color(c(title_color))
                .wrapping(Wrapping::None),
        ]
        .spacing(9)
        .align_y(Alignment::Center)
        .width(Fill),
        text(subtitle_text)
            .size(if glass { 12.5 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(muted))
            .wrapping(Wrapping::Word),
    ]
    .spacing(5)
    .width(Fill);
    if let Some(extra) = extra {
        col = col.push(container(extra).padding(iced::Padding {
            top: 6.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }));
    }
    panel_surface(
        app,
        col.into(),
        iced::Padding {
            top: 11.0,
            right: 13.0,
            bottom: 12.0,
            left: 13.0,
        },
        if glass { 22.0 } else { 0.0 },
        true,
    )
}

// ---------------------------------------------------------------------------
// PC Remote (LAN desktop control)
// ---------------------------------------------------------------------------

fn remote_input_field<'a>(
    app: &'a App,
    id: &'static str,
    placeholder: &'a str,
    value: &'a str,
    icon_bytes: &'static [u8],
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let input = text_input(placeholder, value)
        .id(id)
        .on_input(on_input)
        .padding(iced::Padding {
            top: 11.0,
            right: 8.0,
            bottom: 11.0,
            left: 4.0,
        })
        .size(14.0)
        .font(ui_regular(mode))
        .style(field_input_style(t, mode));
    let icon_color = if glass { t.glass.text_muted } else { t.text_muted };
    container(
        row![
            container(icon(icon_bytes, 16.0, c(icon_color))).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 12.0,
            }),
            container(input).width(Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .height(Length::Fixed(46.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass {
            t.glass.input
        } else {
            t.input
        }))),
        border: Border {
            color: c(if glass { t.glass.border } else { t.border }),
            width: 1.0,
            radius: if glass { 999.0.into() } else { 0.0.into() },
        },
        ..Default::default()
    })
    .into()
}

fn remote_art<'a>(app: &'a App, size: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let g = t.glass;
    let radius = if glass { 22.0 } else { 0.0 };
    let handle = app.remote_client.artwork.as_ref();
    let art_opacity = cover_fade_opacity(app);
    let ratio = match handle {
        Some(iced::widget::image::Handle::Rgba { width, height, .. }) => {
            (*width as f32 / (*height).max(1) as f32).clamp(0.5, 2.4)
        }
        _ => 1.0,
    };
    let (frame_w, frame_h) = if (ratio - 1.0).abs() <= 0.12 {
        (size, size)
    } else {
        (size, (size / ratio).clamp(size * 0.52, size * 0.94))
    };
    let inner: Element<'a, Message> = if let Some(handle) = handle {
        image(handle.clone())
            .width(Length::Fixed(frame_w))
            .height(Length::Fixed(frame_h))
            .content_fit(ContentFit::Fill)
            .border_radius(radius)
            .opacity(art_opacity)
            .into()
    } else {
        container(icon(
            icons::GLOBE,
            size.min(frame_w) * 0.28,
            c(if glass { g.accent } else { t.text_muted }),
        ))
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .into()
    };
    container(
        container(inner)
            .width(Length::Fixed(frame_w))
            .height(Length::Fixed(frame_h))
            .clip(true),
    )
    .width(Length::Fixed(frame_w))
    .height(Length::Fixed(frame_h))
    .clip(true)
    .style(move |_| {
        if glass {
            container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    gradient::Linear::new(0.9).add_stops([
                        gradient::ColorStop {
                            offset: 0.0,
                            color: c(if effects { g.surface_strong } else { g.surface_solid }),
                        },
                        gradient::ColorStop {
                            offset: 1.0,
                            color: c(if effects {
                                g.input.mix(t.glass.accent_soft, 0.25)
                            } else {
                                g.surface_solid
                            }),
                        },
                    ]),
                ))),
                border: Border {
                    color: c(if effects { t.overlay_rim() } else { g.border_strong }),
                    width: 1.0,
                    radius: radius.into(),
                },
                shadow: Shadow {
                    color: c(g.shadow),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 22.0,
                },
                ..Default::default()
            }
        } else {
            container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.input))),
                border: Border {
                    color: c(t.border_bright),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            }
        }
    })
    .into()
}

fn remote_connected_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let content_w = (screen_w - H_PAD * 2.0).max(280.0);
    let client = &app.remote_client;
    let Some(snapshot) = client.snapshot.as_ref() else {
        return event_barrier(space());
    };
    let track = snapshot.track.as_ref();
    let position = app
        .remote_position_secs()
        .clamp(0.0, snapshot.duration_ms.max(1) as f64 / 1000.0);
    let duration_secs = snapshot.duration_ms as f64 / 1000.0;
    let address = app.remote_display_name();
    let address_fit = fit_text(&address, screen_w - 180.0, if glass { 12.0 } else { 11.0 }, !glass);
    let live_dot = container(space())
        .width(Length::Fixed(8.0))
        .height(Length::Fixed(8.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass { g.accent } else { t.border_bright }))),
            border: Border {
                radius: if glass { 999.0.into() } else { 0.0.into() },
                ..Default::default()
            },
            shadow: Shadow {
                color: c(if glass { g.accent_glow } else { t.border_bright.with_alpha(0.35) }),
                offset: Vector::new(0.0, 0.0),
                blur_radius: 6.0,
            },
            ..Default::default()
        });
    let top_bar = container(
        row![
            icon_button(
                app,
                "remote-top-back",
                icons::ARROW_LEFT,
                18.0,
                36.0,
                mode_variant(glass, false, false),
                true,
                false,
                Some(Message::MobileCloseRemote),
            ),
            live_dot,
            text(address_fit)
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright }))
                .wrapping(Wrapping::None)
                .width(Fill),
            icon_button(
                app,
                "remote-queue-toggle",
                icons::LIST_MUSIC,
                16.0,
                36.0,
                mode_variant(glass, app.mobile_queue_open, false),
                true,
                app.mobile_queue_open,
                Some(Message::MobileToggleQueue),
            ),
            action_button(
                app,
                "remote-disconnect-top",
                Some(icons::X),
                if glass { "This phone" } else { "[ PHONE ]" },
                ButtonKind::Danger,
                Length::Shrink,
                true,
                Some(Message::RemoteDisconnect),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(if glass { [6, 8] } else { [5, 7] })
    .width(Fill)
    .style(move |_| {
        let mut style = panel_style(t, mode, false);
        if glass {
            style.border.radius = 16.0.into();
        }
        style
    });

    let title_raw = track
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "PC is idle".to_string());
    let artist_line = match track {
        Some(track) => {
            if let Some(album) = track.album.as_ref().filter(|album| !album.trim().is_empty()) {
                format!("{} · {}", track.artist, album)
            } else if track.artist.trim().is_empty() {
                "Unknown artist".to_string()
            } else {
                track.artist.clone()
            }
        }
        None => "Start playback on the PC".to_string(),
    };
    let hero_text_w = (content_w - 20.0 - 74.0 - 10.0).max(100.0);
    let title_fit = fit_text(&title_raw, hero_text_w * 1.55, if glass { 16.0 } else { 14.0 }, !glass);
    let artist_fit = fit_text(&artist_line, hero_text_w, if glass { 11.5 } else { 10.5 }, !glass);
    let seek = slider(
        0.0..=duration_secs.max(1.0) as f32,
        position as f32,
        Message::RemoteSeekChanged,
    )
    .step(0.25_f32)
    .on_release(Message::RemoteSeekCommit)
    .style(mobile_slider_style(t, mode))
    .width(Fill);
    let times = row![
        text(format_time(position))
            .size(if glass { 10.5 } else { 10.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        space().width(Fill),
        text(format_time(duration_secs))
            .size(if glass { 10.5 } else { 10.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
    ]
    .width(Fill);
    let shuffle_active = snapshot.shuffle;
    let repeat_active = snapshot.repeat != "off";
    let repeat_icon = if snapshot.repeat == "one" {
        icons::REPEAT_ONE
    } else {
        icons::REPEAT
    };
    let play_icon = if snapshot.playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let transport_row = row![
        icon_button(
            app,
            "remote-shuffle",
            icons::SHUFFLE,
            18.0,
            38.0,
            mode_variant(glass, shuffle_active, false),
            true,
            shuffle_active,
            Some(Message::RemoteCommand {
                command: "shuffle".to_string(),
                value: None,
            }),
        ),
        icon_button(
            app,
            "remote-prev",
            icons::SKIP_BACK,
            20.0,
            42.0,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::RemoteCommand {
                command: "prev".to_string(),
                value: None,
            }),
        ),
        icon_button(
            app,
            "remote-play",
            play_icon,
            22.0,
            52.0,
            mode_variant(glass, false, true),
            true,
            false,
            Some(Message::RemoteCommand {
                command: "toggle".to_string(),
                value: None,
            }),
        ),
        icon_button(
            app,
            "remote-next",
            icons::SKIP_FORWARD,
            20.0,
            42.0,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::RemoteCommand {
                command: "next".to_string(),
                value: None,
            }),
        ),
        icon_button(
            app,
            "remote-repeat",
            repeat_icon,
            18.0,
            38.0,
            mode_variant(glass, repeat_active, false),
            true,
            repeat_active,
            Some(Message::RemoteCommand {
                command: "repeat".to_string(),
                value: None,
            }),
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    let remote_volume = client
        .pending_volume
        .map(|(value, _)| value)
        .unwrap_or(snapshot.volume)
        .clamp(0.0, 1.0);
    let volume_row = row![
        icon(icons::VOLUME_2, 15.0, c(if glass { g.text_muted } else { t.text_muted })),
        container(
            slider(0.0..=1.0, remote_volume, Message::RemoteVolumeChanged)
                .step(0.01_f32)
                .on_release(Message::RemoteVolumeCommit)
                .style(mobile_slider_style(t, mode))
                .width(Fill)
        )
        .width(Fill),
        text(format!("PC {}%", (remote_volume * 100.0).round() as u32))
            .size(if glass { 10.0 } else { 9.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);
    let player_card = container(
        column![
            row![
                remote_art(app, 70.0),
                column![
                    text(title_fit)
                        .size(if glass { 16.0 } else { 14.0 })
                        .font(ui_weight(mode, iced::font::Weight::Bold))
                        .color(c(if glass { g.text_bright } else { t.text_bright }))
                        .wrapping(Wrapping::None)
                        .width(Fill),
                    text(artist_fit)
                        .size(if glass { 11.5 } else { 10.5 })
                        .font(ui_regular(mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted }))
                        .wrapping(Wrapping::None)
                        .width(Fill),
                ]
                .spacing(2)
                .width(Fill)
                .align_x(Alignment::Start),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill),
            column![seek, times].spacing(0).width(Fill),
            container(transport_row).center_x(Fill).width(Fill),
            volume_row,
        ]
        .spacing(5)
        .width(Fill),
    )
    .padding(if glass { [9, 10] } else { [7, 8] })
    .width(Fill)
    .style(move |_| {
        let mut style = panel_style(t, mode, false);
        if glass {
            style.border.radius = 20.0.into();
            style.shadow = Shadow {
                color: c(g.highlight.with_alpha(0.10)),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            };
        }
        style
    });

    let romanized_mode = app.settings.lyrics_display_mode == "romanized";
    let romaji_label = if glass {
        if romanized_mode { "Original" } else { "Romaji" }
    } else if romanized_mode {
        "[ ORIGINAL ]"
    } else {
        "[ ROMAJI ]"
    };
    let lyrics_header = row![
        icon(icons::AUDIO_LINES, 14.0, c(if glass { g.accent } else { t.border_bright })),
        text(if glass { "PC Lyrics" } else { "[ PC LYRICS ]" })
            .size(if glass { 12.5 } else { 11.0 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright })),
        space().width(Fill),
        action_button(
            app,
            "remote-lyrics-romaji",
            Some(icons::GLOBE),
            romaji_label,
            mode_variant(glass, romanized_mode, false),
            Length::Shrink,
            true,
            Some(Message::SetLyricsMode(if romanized_mode {
                "original".to_string()
            } else {
                "romanized".to_string()
            })),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);
    let mut lyrics_col = column![lyrics_header].spacing(5).width(Fill).height(Fill);
    if snapshot.lyrics.is_empty() {
        lyrics_col = lyrics_col.push(
            text(if glass {
                "No lyrics available on the PC for this track yet."
            } else {
                "> no lyrics available on pc"
            })
            .size(if glass { 11.5 } else { 10.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
        );
    } else {
        let romanized = if romanized_mode {
            client.romanized.as_ref()
        } else {
            None
        };
        let view_lines: Vec<LyricViewLine<'_>> = snapshot
            .lyrics
            .iter()
            .enumerate()
            .map(|(index, line)| LyricViewLine {
                time: line.time,
                end_time: line.end_time,
                text: line.text.as_str(),
                romanized: romanized
                    .and_then(|rom| rom.lines.get(index))
                    .map(String::as_str),
            })
            .collect();
        lyrics_col = lyrics_col.push(lyrics_lines_element(
            app,
            &view_lines,
            position,
            true,
            "mobile-remote-lyrics-scroll",
        ));
        if romanized_mode
            && client
                .romanized
                .as_ref()
                .is_some_and(|rom| rom.incomplete_japanese)
        {
            lyrics_col = lyrics_col.push(
                text(if glass {
                    "Partial romaji: unresolved kanji remain."
                } else {
                    "> partial romaji: unresolved kanji remain"
                })
                .size(if glass { 9.5 } else { 9.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            );
        }
    }
    let lyrics_pane = container(
        container(lyrics_col)
            .padding(if glass { [8, 10] } else { [6, 8] })
            .width(Fill)
            .height(Fill)
            .style(move |_| {
                let mut style = panel_style(t, mode, false);
                if glass {
                    style.border.radius = 18.0.into();
                }
                style
            }),
    )
    .width(Fill)
    .height(Fill);

    let mut top_col = column![
        container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
        top_bar
    ]
    .spacing(6)
    .width(Fill);
    if let Some(error) = &client.error {
        top_col = top_col.push(
            text(error.clone())
                .size(if glass { 10.5 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(t.danger))
                .wrapping(Wrapping::Word),
        );
    }
    if let Some(upload) = &app.remote_upload {
        top_col = top_col.push(
            text(format!(
                "Sending '{}' to {}… {}%",
                upload.title,
                app.remote_display_name(),
                upload.percent()
            ))
                .size(if glass { 11.0 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.accent } else { t.border_bright }))
                .wrapping(Wrapping::Word),
        );
    } else if let Some(status) = &app.remote_status {
        top_col = top_col.push(
            text(format!("⟳ {status}"))
                .size(if glass { 11.0 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.accent } else { t.border_bright }))
                .wrapping(Wrapping::Word),
        );
    }
    top_col = top_col.push(player_card);
    let top_zone = swipe_down(
        top_col.into(),
        true,
        app.mobile_sheet_gesture.clone(),
    );
    let queue_t = anim(app, "mobile:queue");
    let queue_open = app.mobile_queue_open;
    let (panel, panel_progress): (Element<'_, Message>, f32) = if queue_open {
        (
            container(remote_queue_panel(app, queue_t))
                .height(Fill)
                .width(Fill)
                .into(),
            if app.settings.animations_enabled { queue_t } else { 1.0 },
        )
    } else {
        let progress = if app.settings.animations_enabled {
            if queue_t > 0.02 { 1.0 - queue_t } else { 1.0 }
        } else {
            1.0
        };
        (lyrics_pane.into(), progress)
    };
    let panel = if queue_open {
        reveal_height(panel, panel_progress)
    } else {
        let lyrics_gate = app.mobile_lyrics_scroll_y <= 1.0;
        reveal_height(
            swipe_down(panel, lyrics_gate, app.mobile_sheet_gesture.clone()),
            panel_progress,
        )
    };
    let layout = column![
        top_zone,
        container(panel).height(Fill).width(Fill)
    ]
    .spacing(6)
    .width(Fill)
    .height(Fill);
    container(layout)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: 4.0,
            right: H_PAD,
            bottom: 4.0,
            left: H_PAD,
        })
        .into()
}

fn remote_overlay_layer(
    app: &App,
    ease: f32,
    offset: f32,
    _total_h: f32,
) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let insets = app.safe_insets;
    let screen_h = app.window_size.height.max(640.0);
    let _ = ease;
    let content = container(remote_view(app))
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: insets.top + 4.0,
            right: insets.right,
            bottom: insets.bottom + 4.0,
            left: insets.left,
        });
    let sheet = stack(vec![
        ambient_background(app, true),
        content.into(),
    ])
    .width(Fill)
    .height(Fill);
    column![
        space().height(Length::Fixed(offset.max(0.0))),
        container(sheet)
            .width(Fill)
            .height(Length::Fixed(screen_h))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.bg))),
                border: Border {
                    color: if glass {
                        c(t.overlay_rim())
                    } else {
                        c(t.border_bright)
                    },
                    width: if offset > 0.5 { 1.0 } else { 0.0 },
                    radius: if glass && offset > 0.5 {
                        28.0.into()
                    } else {
                        0.0.into()
                    },
                },
                shadow: if glass && offset > 0.5 {
                    Shadow {
                        color: c(t.glass.shadow),
                        offset: Vector::new(0.0, -8.0),
                        blur_radius: 30.0,
                    }
                } else {
                    Shadow::default()
                },
                ..Default::default()
            }),
    ]
    .width(Fill)
    .height(Length::Fixed(screen_h.max(640.0)))
    .clip(true)
    .into()
}

fn remote_view_inner(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let content_w = (screen_w - H_PAD * 2.0).max(280.0);
    let client = &app.remote_client;
    let connected = client.connected;
    if connected && client.snapshot.is_some() {
        return remote_connected_view(app);
    }

    let back_btn = action_button(
        app,
        "remote-back",
        Some(icons::ARROW_LEFT),
        if glass { "Back" } else { "[ BACK ]" },
        mode_variant(glass, false, false),
        Length::Shrink,
        true,
        Some(Message::MobileCloseRemote),
    );
    let status_badge_el = if connected {
        status_badge(app, "Connected".to_string(), BadgeTone::Good)
    } else if client.connecting {
        status_badge(app, "Connecting".to_string(), BadgeTone::Warn)
    } else {
        status_badge(app, "Not connected".to_string(), BadgeTone::Muted)
    };
    let header = container(
        column![
            row![
                back_btn,
                text(if glass { "PC Remote" } else { "> PC REMOTE" })
                    .size(if glass { 18.0 } else { 14.0 })
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text_bright } else { t.text_bright }))
                    .width(Fill),
                status_badge_el,
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
            text(if glass {
                "Local-network remote control · no PIN · auto-discovery"
            } else {
                "> LAN remote · no PIN · local network only"
            })
            .size(if glass { 11.0 } else { 10.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        ]
        .spacing(5)
        .width(Fill),
    )
    .padding(if glass { [9, 11] } else { [7, 9] })
    .width(Fill)
    .style(move |_| {
        let mut style = panel_style(t, mode, false);
        if glass {
            style.border.radius = 18.0.into();
        }
        style
    });

    let mut content = column![].spacing(10).width(Fill);

    if let Some(notice) = &client.notice {
        let accent = if glass { g.accent } else { t.border_bright };
        let notice_banner: Element<'_, Message> = container(
            row![
                icon(icons::CHECK, 15.0, c(accent)),
                text(notice.clone())
                    .size(if glass { 12.0 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_bright } else { t.text_bright }))
                    .wrapping(Wrapping::Word)
                    .width(Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(if glass { [9, 10] } else { [7, 8] })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass {
                g.accent_soft.with_alpha(0.75)
            } else {
                t.input
            }))),
            border: Border {
                color: c(if glass {
                    g.accent.with_alpha(0.45)
                } else {
                    t.border_bright
                }),
                width: 1.0,
                radius: if glass { 14.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        })
        .into();
        content = content.push(notice_banner);
    }

    if let Some(error) = &client.error {
        let danger = t.danger;
        let error_banner: Element<'_, Message> = container(
            row![
                icon(icons::TRIANGLE_ALERT, 15.0, c(danger)),
                text(error.clone())
                    .size(if glass { 12.0 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(danger))
                    .wrapping(Wrapping::Word)
                    .width(Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(if glass { [9, 10] } else { [7, 8] })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(danger.with_alpha(0.10)))),
            border: Border {
                color: c(danger.with_alpha(0.40)),
                width: 1.0,
                radius: if glass { 14.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        })
        .into();
        content = content.push(error_banner);
    }

    if !connected {
        let address_field = remote_input_field(
            app,
            "remote-address-input",
            if glass { "PC address (e.g. 192.168.1.20:47821)" } else { "> PC IP:PORT" },
            &app.settings.remote_pc_address,
            icons::GLOBE,
            Message::RemoteAddressChanged,
        );

        // Discovered PCs are shown first so connecting is a single tap and
        // never asks for a pairing PIN.
        let mut discovered_col = column![
            row![
                text(if glass { "Nearby PCs" } else { "> NEARBY PCS" })
                    .size(if glass { 14.0 } else { 11.5 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
                space().width(Fill),
                action_button(
                    app,
                    "remote-scan-top",
                    if client.discovering { None } else { Some(icons::REFRESH_CW) },
                    if client.discovering {
                        if glass { "Scanning..." } else { "[ ... ]" }
                    } else if glass {
                        "Refresh"
                    } else {
                        "[ REFRESH ]"
                    },
                    mode_variant(glass, false, false),
                    Length::Shrink,
                    !client.discovering && !client.connecting,
                    Some(Message::RemoteDiscover),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        ]
        .spacing(7)
        .width(Fill);
        if client.discovering {
            discovered_col = discovered_col.push(activity_bar(app, content_w - 26.0, 3.0));
        }
        if client.discovered.is_empty() {
            discovered_col = discovered_col.push(
                text(if client.discovering {
                    if glass {
                        "Scanning the local network for AuroraMP PCs..."
                    } else {
                        "> scanning local network..."
                    }
                } else if glass {
                    "No AuroraMP PC found yet. Tap Refresh, or enter IP:PORT below."
                } else {
                    "> no pc found · tap refresh or enter ip:port"
                })
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
            );
        }
        for pc in &client.discovered {
            let hostname = if pc.hostname.trim().is_empty() {
                pc.name.clone()
            } else {
                pc.hostname.clone()
            };
            let label = fit_text(&hostname, content_w - 170.0, 14.0, !glass);
            let addr = fit_text(
                &format!("{}:{}", pc.address, pc.port),
                content_w - 170.0,
                11.0,
                true,
            );
            let target = format!("{}:{}", pc.address, pc.port);
            discovered_col = discovered_col.push(
                container(
                    row![
                        container(icon(icons::GLOBE, 18.0, c(if glass { g.accent } else { t.border_bright })))
                            .width(36.0)
                            .height(36.0)
                            .center_x(Length::Fixed(36.0))
                            .center_y(Length::Fixed(36.0)),
                        column![
                            text(label)
                                .size(if glass { 14.0 } else { 12.5 })
                                .font(ui_weight(mode, iced::font::Weight::Bold))
                                .color(c(if glass { g.text_bright } else { t.text_bright }))
                                .wrapping(Wrapping::None),
                            text(addr)
                                .size(if glass { 11.0 } else { 10.0 })
                                .font(ui_regular(mode))
                                .color(c(if glass { g.text_muted } else { t.text_muted }))
                                .wrapping(Wrapping::None),
                        ]
                        .spacing(1)
                        .width(Fill),
                        action_button(
                            app,
                            &format!("remote-connect-discovered-{}", target),
                            Some(icons::GLOBE),
                            if client.connecting {
                                if glass { "Connecting..." } else { "[ ... ]" }
                            } else if glass {
                                "Connect"
                            } else {
                                "[ CONNECT ]"
                            },
                            mode_variant(glass, false, true),
                            Length::Shrink,
                            !client.connecting,
                            if client.connecting {
                                None
                            } else {
                                Some(Message::RemoteConnect {
                                    address: target,
                                    hostname: Some(pc.hostname.clone()),
                                })
                            },
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
                )
                .padding([7, 9])
                .width(Fill)
                .style(move |_| {
                    let mut s = row_card_style(t, mode, false);
                    if glass {
                        s.border.radius = 14.0.into();
                    }
                    s
                }),
            );
        }
        content = content.push(panel_surface(
            app,
            discovered_col.into(),
            iced::Padding {
                top: 11.0,
                right: 12.0,
                bottom: 11.0,
                left: 12.0,
            },
            if glass { 20.0 } else { 0.0 },
            false,
        ));

        let connect_row = row![
            container(action_button(
                app,
                "remote-scan",
                if client.discovering { None } else { Some(icons::REFRESH_CW) },
                if client.discovering {
                    if glass { "Scanning..." } else { "[ SCANNING... ]" }
                } else if glass {
                    "Scan LAN"
                } else {
                    "[ SCAN LAN ]"
                },
                mode_variant(glass, false, false),
                Fill,
                !client.discovering && !client.connecting,
                Some(Message::RemoteDiscover),
            ))
            .width(FillPortion(1)),
            container(action_button(
                app,
                "remote-connect",
                Some(icons::GLOBE),
                if client.connecting {
                    if glass { "Connecting..." } else { "[ CONNECTING... ]" }
                } else if glass {
                    "Connect"
                } else {
                    "[ CONNECT ]"
                },
                mode_variant(glass, false, true),
                Fill,
                !client.connecting,
                if client.connecting {
                    None
                } else {
                    Some(Message::RemoteConnect {
                        address: app.settings.remote_pc_address.clone(),
                        hostname: None,
                    })
                },
            ))
            .width(FillPortion(1)),
        ]
        .spacing(8)
        .width(Fill);

        let mut connect_col = column![
            text(if glass { "Connect by address" } else { "> CONNECT BY ADDRESS" })
                .size(if glass { 15.5 } else { 12.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright })),
            address_field,
            connect_row,
            text(if glass {
                "Enable LAN Remote in Settings on the PC. No PIN is needed on your local network; fall back to manual IP:PORT if broadcasts are blocked."
            } else {
                "> enable LAN Remote on PC settings · no PIN · manual IP:PORT fallback"
            })
            .size(if glass { 11.0 } else { 10.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
        ]
        .spacing(9)
        .width(Fill);
        if !app.settings.remote_pc_address.trim().is_empty() {
            let saved_host = app.settings.remote_pc_hostname.trim();
            let saved_label = if saved_host.is_empty() {
                app.settings.remote_pc_address.clone()
            } else {
                format!("{saved_host} · {}", app.settings.remote_pc_address)
            };
            connect_col = connect_col.push(
                row![
                    text(if glass {
                        format!(
                            "Saved PC: {}",
                            fit_text(&saved_label, content_w - 150.0, 11.0, true)
                        )
                    } else {
                        format!(
                            "> SAVED: {}",
                            fit_text(&saved_label, content_w - 150.0, 10.0, true)
                        )
                    })
                    .size(if glass { 11.0 } else { 10.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
                    space().width(Fill),
                    action_button(
                        app,
                        "remote-reconnect-saved",
                        Some(icons::REFRESH_CW),
                        if glass { "Reconnect" } else { "[ RECONNECT ]" },
                        mode_variant(glass, false, false),
                        Length::Shrink,
                        !client.connecting,
                        Some(Message::RemoteConnect {
                            address: app.settings.remote_pc_address.clone(),
                            hostname: if saved_host.is_empty() {
                                None
                            } else {
                                Some(saved_host.to_string())
                            },
                        }),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill),
            );
        }
        content = content.push(panel_surface(
            app,
            connect_col.into(),
            iced::Padding {
                top: 13.0,
                right: 13.0,
                bottom: 13.0,
                left: 13.0,
            },
            if glass { 22.0 } else { 0.0 },
            true,
        ));
    } else if let Some(snapshot) = client.snapshot.as_ref() {
        let track = snapshot.track.as_ref();
        let position = app.remote_position_secs().clamp(0.0, snapshot.duration_ms as f64 / 1000.0);
        let duration_secs = snapshot.duration_ms as f64 / 1000.0;
        let art_size = (screen_w - 100.0).clamp(160.0, 300.0);
        let title_raw = track
            .map(|track| track.title.clone())
            .unwrap_or_else(|| "PC is idle".to_string());
        let title_fit = fit_text(&title_raw, (content_w - 40.0) * 1.75, if glass { 20.0 } else { 17.0 }, !glass);
        let artist_line = match track {
            Some(track) => {
                if let Some(album) = track.album.as_ref().filter(|album| !album.trim().is_empty()) {
                    format!("{} · {}", track.artist, album)
                } else if track.artist.trim().is_empty() {
                    "Unknown artist".to_string()
                } else {
                    track.artist.clone()
                }
            }
            None => "Start playback on the PC or choose a track there.".to_string(),
        };
        let artist_fit = fit_text(&artist_line, content_w - 40.0, if glass { 13.0 } else { 11.5 }, !glass);
        let mut player_col = column![
            container(remote_art(app, art_size)).width(Fill).center_x(Fill),
            text(title_fit)
                .size(if glass { 20.0 } else { 17.0 })
                .font(ui_weight(mode, iced::font::Weight::Bold))
                .color(c(if glass { g.text_bright } else { t.text_bright }))
                .align_x(Alignment::Center)
                .wrapping(Wrapping::Word)
                .width(Fill),
            text(artist_fit)
                .size(if glass { 13.0 } else { 11.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .align_x(Alignment::Center)
                .wrapping(Wrapping::None)
                .width(Fill),
        ]
        .spacing(7)
        .width(Fill)
        .align_x(Alignment::Center);

        let seek = slider(
            0.0..=duration_secs.max(1.0) as f32,
            position as f32,
            Message::RemoteSeekChanged,
        )
        .step(0.25_f32)
        .on_release(Message::RemoteSeekCommit)
        .style(mobile_slider_style(t, mode))
        .width(Fill);
        let times = row![
            text(format_time(position))
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            space().width(Fill),
            text(format_time(duration_secs))
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
        ]
        .width(Fill);
        player_col = player_col.push(column![seek, times].spacing(2).width(Fill));

        let shuffle_active = snapshot.shuffle;
        let repeat_active = snapshot.repeat != "off";
        let repeat_icon = if snapshot.repeat == "one" {
            icons::REPEAT_ONE
        } else {
            icons::REPEAT
        };
        let play_icon = if snapshot.playing {
            icons::PAUSE_FILLED
        } else {
            icons::PLAY_FILLED
        };
        let transport_row = row![
            icon_button(
                app,
                "remote-shuffle",
                icons::SHUFFLE,
                20.0,
                44.0,
                mode_variant(glass, shuffle_active, false),
                true,
                shuffle_active,
                Some(Message::RemoteCommand {
                    command: "shuffle".to_string(),
                    value: None,
                }),
            ),
            icon_button(
                app,
                "remote-prev",
                icons::SKIP_BACK,
                22.0,
                48.0,
                mode_variant(glass, false, false),
                true,
                false,
                Some(Message::RemoteCommand {
                    command: "prev".to_string(),
                    value: None,
                }),
            ),
            icon_button(
                app,
                "remote-play",
                play_icon,
                24.0,
                62.0,
                mode_variant(glass, false, true),
                true,
                false,
                Some(Message::RemoteCommand {
                    command: "toggle".to_string(),
                    value: None,
                }),
            ),
            icon_button(
                app,
                "remote-next",
                icons::SKIP_FORWARD,
                22.0,
                48.0,
                mode_variant(glass, false, false),
                true,
                false,
                Some(Message::RemoteCommand {
                    command: "next".to_string(),
                    value: None,
                }),
            ),
            icon_button(
                app,
                "remote-repeat",
                repeat_icon,
                20.0,
                44.0,
                mode_variant(glass, repeat_active, false),
                true,
                repeat_active,
                Some(Message::RemoteCommand {
                    command: "repeat".to_string(),
                    value: None,
                }),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        player_col = player_col.push(container(transport_row).center_x(Fill).width(Fill));

        let remote_volume = client
            .pending_volume
            .map(|(value, _)| value)
            .unwrap_or(snapshot.volume)
            .clamp(0.0, 1.0);
        let volume_row = row![
            icon(icons::VOLUME_2, 17.0, c(if glass { g.text_muted } else { t.text_muted })),
            container(
                slider(0.0..=1.0, remote_volume, Message::RemoteVolumeChanged)
                    .step(0.01_f32)
                    .on_release(Message::RemoteVolumeCommit)
                    .style(mobile_slider_style(t, mode))
                    .width(Fill)
            )
            .width(Fill),
            text(format!("PC {}%", (remote_volume * 100.0).round() as u32))
                .size(if glass { 10.5 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill);
        player_col = player_col.push(volume_row);

        content = content.push(panel_surface(
            app,
            player_col.into(),
            iced::Padding {
                top: 14.0,
                right: 14.0,
                bottom: 13.0,
                left: 14.0,
            },
            if glass { 24.0 } else { 0.0 },
            true,
        ));

        // Remote lyrics
        let romanized_mode = app.settings.lyrics_display_mode == "romanized";
        let romaji_label = if glass {
            if romanized_mode { "Original" } else { "Romaji" }
        } else if romanized_mode {
            "[ ORIGINAL ]"
        } else {
            "[ ROMAJI ]"
        };
        let lyrics_header = row![
            icon(icons::AUDIO_LINES, 15.0, c(if glass { g.accent } else { t.border_bright })),
            text(if glass { "PC Lyrics" } else { "[ PC LYRICS ]" })
                .size(if glass { 13.5 } else { 11.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright })),
            space().width(Fill),
            action_button(
                app,
                "remote-lyrics-romaji",
                Some(icons::GLOBE),
                romaji_label,
                mode_variant(glass, romanized_mode, false),
                Length::Shrink,
                true,
                Some(Message::SetLyricsMode(if romanized_mode {
                    "original".to_string()
                } else {
                    "romanized".to_string()
                })),
            ),
        ]
        .spacing(7)
        .align_y(Alignment::Center)
        .width(Fill);
        let mut lyrics_col = column![lyrics_header].spacing(8).width(Fill);
        if snapshot.lyrics.is_empty() {
            lyrics_col = lyrics_col.push(
                text(if glass {
                    "No lyrics available on the PC for this track yet."
                } else {
                    "> no lyrics available on pc"
                })
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
            );
        } else {
            let romanized = if romanized_mode {
                client.romanized.as_ref()
            } else {
                None
            };
            let view_lines: Vec<LyricViewLine<'_>> = snapshot
                .lyrics
                .iter()
                .enumerate()
                .map(|(index, line)| LyricViewLine {
                    time: line.time,
                    end_time: line.end_time,
                    text: line.text.as_str(),
                    romanized: romanized
                        .and_then(|rom| rom.lines.get(index))
                        .map(String::as_str),
                })
                .collect();
            lyrics_col = lyrics_col.push(lyrics_lines_element(
                app,
                &view_lines,
                position,
                true,
                "mobile-remote-lyrics-scroll",
            ));
            if romanized_mode
                && client
                    .romanized
                    .as_ref()
                    .is_some_and(|rom| rom.incomplete_japanese)
            {
                lyrics_col = lyrics_col.push(
                    text(if glass {
                        "Partial romaji: some kanji readings could not be resolved offline."
                    } else {
                        "> partial romaji: unresolved kanji remain"
                    })
                    .size(if glass { 10.0 } else { 9.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
                );
            }
            lyrics_col = lyrics_col.push(
                text(if glass {
                    "Tap a line to seek the PC · drag to scroll"
                } else {
                    "> tap line: remote seek / drag: scroll"
                })
                .size(if glass { 10.5 } else { 9.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            );
        }
        content = content.push(panel_surface(
            app,
            lyrics_col.into(),
            iced::Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
            if glass { 22.0 } else { 0.0 },
            true,
        ));
    } else {
        content = content.push(
            container(
                row![
                    activity_dots(app, 18.0),
                    text(if glass {
                        "Loading PC playback state..."
                    } else {
                        "> loading pc state..."
                    })
                    .size(if glass { 12.5 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .padding(14)
            .width(Fill)
            .style(move |_| {
                let mut s = panel_style(t, mode, false);
                if glass {
                    s.border.radius = 18.0.into();
                }
                s
            }),
        );
    }

    if connected {
        content = content.push(action_button(
            app,
            "remote-disconnect",
            Some(icons::X),
            if glass {
                "Disconnect PC & use local playback"
            } else {
                "[ DISCONNECT PC / LOCAL PLAYBACK ]"
            },
            ButtonKind::Danger,
            Fill,
            true,
            Some(Message::RemoteDisconnect),
        ));
    }

    let scroll_content = column![content, space().height(10)]
        .width(Fill)
        .padding(iced::Padding {
            top: 6.0,
            right: H_PAD,
            bottom: 10.0,
            left: H_PAD,
        });
    let header_zone = swipe_down(
        column![
            container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
            header
        ]
        .spacing(4)
        .width(Fill)
        .into(),
        true,
        app.mobile_sheet_gesture.clone(),
    );
    column![
        container(header_zone).padding(iced::Padding {
            top: 4.0,
            right: H_PAD,
            bottom: 0.0,
            left: H_PAD,
        }),
        mscroll_hidden(scroll_content, t, mode)
            .height(Fill)
            .width(Fill),
    ]
    .spacing(2)
    .width(Fill)
    .height(Fill)
    .into()
}

fn remote_view(app: &App) -> Element<'_, Message> {
    let connected_pane = app.remote_client.connected && app.remote_client.snapshot.is_some();
    let pane_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(anim(app, "mobile:remote-pane").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let pane_offset = if app.settings.animations_enabled {
        if connected_pane {
            (1.0 - pane_t) * 8.0
        } else {
            pane_t * 8.0
        }
    } else {
        0.0
    };
    container(remote_view_inner(app))
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: pane_offset,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into()
}

// ---------------------------------------------------------------------------
// Overlay event barrier
// ---------------------------------------------------------------------------

struct EventBarrier<'a> {
    content: Element<'a, Message>,
}

fn event_barrier<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(EventBarrier {
        content: content.into(),
    })
}

impl<'a> Widget<Message, Theme, iced::Renderer> for EventBarrier<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<()>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let bounds = layout.bounds();
        let inside_touch = match event {
            Event::Touch(
                TouchEvent::FingerPressed { position, .. }
                | TouchEvent::FingerMoved { position, .. }
                | TouchEvent::FingerLifted { position, .. }
                | TouchEvent::FingerLost { position, .. },
            ) => bounds.contains(*position),
            _ => false,
        };
        let inside_mouse = cursor.is_over(bounds)
            && matches!(
                event,
                Event::Mouse(
                    mouse::Event::ButtonPressed(_)
                        | mouse::Event::ButtonReleased(_)
                        | mouse::Event::CursorMoved { .. }
                        | mouse::Event::WheelScrolled { .. }
                )
            );
        if inside_touch || inside_mouse {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        );
        if interaction == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Idle
        } else {
            interaction
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

// ---------------------------------------------------------------------------
// Swipe-down gesture wrapper (used by Now Playing sheet)
// ---------------------------------------------------------------------------

struct SwipeDown<'a> {
    content: Element<'a, Message>,
    enabled: bool,
    gesture: std::sync::Arc<std::sync::Mutex<crate::state::MobileSheetGesture>>,
}

#[derive(Debug, Clone)]
struct SwipeDownState;

fn swipe_down<'a>(
    content: Element<'a, Message>,
    enabled: bool,
    gesture: std::sync::Arc<std::sync::Mutex<crate::state::MobileSheetGesture>>,
) -> Element<'a, Message> {
    Element::new(SwipeDown {
        content,
        enabled,
        gesture,
    })
}

impl<'a> Widget<Message, Theme, iced::Renderer> for SwipeDown<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SwipeDownState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SwipeDownState)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.enabled {
            match event {
                Event::Touch(TouchEvent::FingerMoved { id, position }) => {
                    let mut action = None;
                    {
                        let mut state = self
                            .gesture
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        if state.finger == Some(*id) {
                            if state.dragging {
                                let now = Instant::now();
                                let dt = state
                                    .last_at
                                    .map(|at| now.saturating_duration_since(at).as_secs_f32())
                                    .unwrap_or(0.016)
                                    .clamp(0.004, 0.10);
                                let dy = position.y - state.last.y;
                                state.velocity = state.velocity * 0.45 + (dy / dt) * 0.55;
                                state.last = *position;
                                state.last_at = Some(now);
                                let offset = (position.y
                                    - state.start.unwrap_or(*position).y)
                                    .max(0.0);
                                action = Some((true, offset));
                            } else if let Some(start) = state.start {
                                let dy = position.y - start.y;
                                if dy > 8.0 {
                                    state.dragging = true;
                                    state.last = *position;
                                    state.last_at = Some(Instant::now());
                                    state.velocity = 0.0;
                                    action = Some((false, dy));
                                }
                            }
                        }
                    }
                    if let Some((continuing, offset)) = action {
                        if !continuing {
                            let lost = Event::Touch(TouchEvent::FingerLost {
                                id: *id,
                                position: *position,
                            });
                            self.content.as_widget_mut().update(
                                &mut tree.children[0],
                                &lost,
                                layout,
                                cursor,
                                renderer,
                                clipboard,
                                shell,
                                viewport,
                            );
                        }
                        shell.publish(Message::MobileSheetDrag { offset });
                        shell.capture_event();
                        return;
                    }
                }
                Event::Touch(
                    TouchEvent::FingerLifted { id, .. }
                    | TouchEvent::FingerLost { id, .. },
                ) => {
                    let mut released = None;
                    {
                        let mut state = self
                            .gesture
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        if state.finger == Some(*id) {
                            let was_dragging = state.dragging;
                            let velocity = state.velocity;
                            state.reset();
                            if was_dragging {
                                released = Some(velocity);
                            }
                        }
                    }
                    if let Some(velocity) = released {
                        shell.publish(Message::MobileSheetRelease { velocity });
                        shell.capture_event();
                        return;
                    }
                }
                _ => {}
            }
        }

        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        if self.enabled {
            if let Event::Touch(TouchEvent::FingerPressed { id, position }) = event {
                if layout.bounds().contains(*position) {
                    let mut state = self
                        .gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    state.reset();
                    state.finger = Some(*id);
                    state.start = Some(*position);
                    state.last = *position;
                    state.last_at = Some(Instant::now());
                    drop(state);
                    // The sheet owns presses inside its drag zone so widgets on
                    // the screen underneath cannot steal focus while dragging.
                    shell.capture_event();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

// ---------------------------------------------------------------------------
// Smooth height reveal + rotating chevron helpers
// ---------------------------------------------------------------------------

struct RevealHeight<'a> {
    content: Element<'a, Message>,
    progress: f32,
}

#[derive(Debug, Clone)]
struct RevealHeightState;

fn reveal_height<'a>(
    content: impl Into<Element<'a, Message>>,
    progress: f32,
) -> Element<'a, Message> {
    Element::new(RevealHeight {
        content: content.into(),
        progress: progress.clamp(0.0, 1.0),
    })
}

impl<'a> Widget<Message, Theme, iced::Renderer> for RevealHeight<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RevealHeightState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(RevealHeightState)
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &limits.loose());
        let size = child.size();
        let clip_h = (size.height * self.progress).max(0.0);
        layout::Node::with_children(Size::new(size.width, clip_h), vec![child])
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.progress >= 0.99 {
            if let Some(child) = layout.children().next() {
                self.content
                    .as_widget_mut()
                    .operate(&mut tree.children[0], child, renderer, operation);
            }
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.progress >= 0.99 {
            if let Some(child) = layout.children().next() {
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    child,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.progress < 0.99 {
            return mouse::Interaction::None;
        }
        if let Some(child) = layout.children().next() {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                child,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::None
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.height <= 0.5 {
            return;
        }
        if let Some(clip) = bounds.intersection(viewport) {
            if let Some(child) = layout.children().next() {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child,
                    cursor,
                    &clip,
                );
            }
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        if self.progress < 0.99 {
            return None;
        }
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                child,
                renderer,
                viewport,
                translation,
            )
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ChevronProgram {
    color: Color,
    angle: f32,
    size: f32,
}

impl canvas::Program<Message> for ChevronProgram {
    type State = ();
    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let scale = (self.size / 18.0).max(0.2);
        let cos = self.angle.cos();
        let sin = self.angle.sin();
        let rotate = |x: f32, y: f32| {
            let x = x * scale;
            let y = y * scale;
            Point::new(center.x + x * cos - y * sin, center.y + x * sin + y * cos)
        };
        let path = canvas::Path::new(|p| {
            p.move_to(rotate(-5.0, -2.5));
            p.line_to(rotate(0.0, 2.5));
            p.line_to(rotate(5.0, -2.5));
        });
        frame.stroke(
            &path,
            canvas::Stroke::default()
                .with_color(self.color)
                .with_width((1.55 * scale).max(1.2))
                .with_line_cap(canvas::LineCap::Round)
                .with_line_join(canvas::LineJoin::Round),
        );
        vec![frame.into_geometry()]
    }
}

fn rotating_chevron_icon(size: f32, color: Color, angle: f32) -> Element<'static, Message> {
    canvas(ChevronProgram { color, angle, size })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

fn chevron_button<'a>(
    app: &'a App,
    id: &str,
    diameter: f32,
    variant: ButtonKind,
    enabled: bool,
    active: bool,
    angle: f32,
    message: Option<Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = glass_mode(app);
    let p = pulse(app, id);
    let fg = if !enabled {
        c(if glass {
            t.glass.text_muted.with_alpha(0.45)
        } else {
            t.text_dim
        })
    } else if active {
        c(t.accent)
    } else {
        button_text_color(app, variant, true)
    };
    let size = 17.0 + if glass && enabled { 1.5 * p } else { 0.0 };
    let content = container(rotating_chevron_icon(size, fg, angle))
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill);
    m_button(
        app,
        id,
        variant,
        iced::Padding::ZERO,
        Length::Fixed(diameter),
        Length::Fixed(diameter),
        if enabled { message } else { None },
        content.into(),
    )
}

// ---------------------------------------------------------------------------
// Long-press and swipe-dismiss wrappers
// ---------------------------------------------------------------------------

struct LongPressable<'a> {
    content: Element<'a, Message>,
    key: String,
    on_long_press: Message,
    gesture: std::sync::Arc<std::sync::Mutex<crate::state::MobileLongPressGesture>>,
}

fn long_press_wrap<'a>(
    content: impl Into<Element<'a, Message>>,
    app: &App,
    key: impl Into<String>,
    on_long_press: Message,
) -> Element<'a, Message> {
    Element::new(LongPressable {
        content: content.into(),
        key: key.into(),
        on_long_press,
        gesture: app.mobile_long_press_gesture.clone(),
    })
}

impl<'a> Widget<Message, Theme, iced::Renderer> for LongPressable<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<()>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        match event {
            Event::Touch(TouchEvent::FingerPressed { id, position }) => {
                let local_position = cursor.position().unwrap_or(*position);
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if bounds.contains(local_position) {
                    {
                        let mut gesture = self
                            .gesture
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        gesture.reset();
                        gesture.key = Some(self.key.clone());
                        gesture.finger = Some(*id);
                        gesture.start = local_position;
                        gesture.last = local_position;
                        gesture.start_at = Some(Instant::now());
                        gesture.last_at = Some(Instant::now());
                    }
                    shell.publish(Message::MobileLongPressStart {
                        key: self.key.clone(),
                    });
                }
                return;
            }
            Event::Touch(TouchEvent::FingerMoved { id, position }) => {
                let local_position = cursor.position().unwrap_or(*position);
                let mut cancel = false;
                {
                    let mut gesture = self
                        .gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    if gesture.key.as_deref() == Some(self.key.as_str())
                        && gesture.finger == Some(*id)
                        && !gesture.cancelled
                    {
                        let dx = (local_position.x - gesture.start.x).abs();
                        let dy = (local_position.y - gesture.start.y).abs();
                        if dx.max(dy) > 10.0 {
                            gesture.cancelled = true;
                            gesture.armed = false;
                            gesture.key = None;
                            gesture.finger = None;
                            cancel = true;
                        }
                    }
                }
                if cancel {
                    shell.publish(Message::MobileLongPressCancel);
                    let lost = Event::Touch(TouchEvent::FingerLost {
                        id: *id,
                        position: *position,
                    });
                    self.content.as_widget_mut().update(
                        &mut tree.children[0],
                        &lost,
                        layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                        viewport,
                    );
                }
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                return;
            }
            Event::Touch(
                TouchEvent::FingerLifted { id, position }
                | TouchEvent::FingerLost { id, position },
            ) => {
                let is_lift = matches!(event, Event::Touch(TouchEvent::FingerLifted { .. }));
                let mut had_active = false;
                let mut activate = false;
                {
                    let mut gesture = self
                        .gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    if gesture.key.as_deref() == Some(self.key.as_str())
                        && gesture.finger == Some(*id)
                    {
                        had_active = true;
                        let elapsed = gesture
                            .start_at
                            .map(|at| at.elapsed().as_secs_f32())
                            .unwrap_or(0.0);
                        activate = is_lift
                            && !gesture.cancelled
                            && !gesture.dragging
                            && (gesture.armed || elapsed >= 0.47);
                        gesture.reset();
                    }
                }
                if had_active {
                    shell.publish(Message::MobileLongPressCancel);
                }
                if activate {
                    let lost = Event::Touch(TouchEvent::FingerLost {
                        id: *id,
                        position: *position,
                    });
                    self.content.as_widget_mut().update(
                        &mut tree.children[0],
                        &lost,
                        layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                        viewport,
                    );
                    shell.publish(self.on_long_press.clone());
                    shell.capture_event();
                    return;
                }
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                return;
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

struct SwipeDismiss<'a> {
    content: Element<'a, Message>,
    on_dismiss: Message,
    gesture: std::sync::Arc<std::sync::Mutex<crate::state::MobileSheetGesture>>,
}

fn swipe_dismiss<'a>(
    content: impl Into<Element<'a, Message>>,
    app: &App,
    on_dismiss: Message,
) -> Element<'a, Message> {
    Element::new(SwipeDismiss {
        content: content.into(),
        on_dismiss,
        gesture: app.mobile_dismiss_gesture.clone(),
    })
}

impl<'a> Widget<Message, Theme, iced::Renderer> for SwipeDismiss<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<()>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        match event {
            Event::Touch(TouchEvent::FingerPressed { id, position }) => {
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if bounds.contains(*position) {
                    let mut gesture = self
                        .gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    gesture.reset();
                    gesture.finger = Some(*id);
                    gesture.start = Some(*position);
                    gesture.last = *position;
                    gesture.last_at = Some(Instant::now());
                }
                return;
            }
            Event::Touch(TouchEvent::FingerMoved { id, position }) => {
                let mut start_drag = false;
                let mut dragging = false;
                let mut cancel = false;
                let mut lost_needed = false;
                {
                    let mut gesture = self
                        .gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    if gesture.finger == Some(*id) {
                        if gesture.dragging {
                            let now = Instant::now();
                            let dt = gesture
                                .last_at
                                .map(|at| now.saturating_duration_since(at).as_secs_f32())
                                .unwrap_or(0.016)
                                .clamp(0.004, 0.10);
                            let dy = position.y - gesture.last.y;
                            gesture.velocity = gesture.velocity * 0.45 + (dy / dt) * 0.55;
                            gesture.last = *position;
                            gesture.last_at = Some(now);
                            dragging = true;
                            start_drag = true;
                        } else {
                            let start = gesture.start.unwrap_or(*position);
                            let dx = (position.x - start.x).abs();
                            let dy = position.y - start.y;
                            if dy > 10.0 && dy > dx * 0.8 {
                                gesture.dragging = true;
                                gesture.last = *position;
                                gesture.last_at = Some(Instant::now());
                                gesture.velocity = 0.0;
                                start_drag = true;
                                lost_needed = true;
                            } else if dy < -10.0 || dx > 10.0 {
                                gesture.reset();
                                cancel = true;
                            }
                        }
                    }
                }
                if start_drag {
                    if lost_needed {
                        let lost = Event::Touch(TouchEvent::FingerLost {
                            id: *id,
                            position: *position,
                        });
                        self.content.as_widget_mut().update(
                            &mut tree.children[0],
                            &lost,
                            layout,
                            cursor,
                            renderer,
                            clipboard,
                            shell,
                            viewport,
                        );
                    }
                    let _ = dragging;
                    shell.capture_event();
                    return;
                }
                let _ = cancel;
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                return;
            }
            Event::Touch(
                TouchEvent::FingerLifted { id, .. } | TouchEvent::FingerLost { id, .. },
            ) => {
                let mut was_dragging = false;
                let mut dismiss = false;
                {
                    let mut gesture = self
                        .gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    if gesture.finger == Some(*id) {
                        was_dragging = gesture.dragging;
                        if was_dragging {
                            let start = gesture.start.unwrap_or(gesture.last);
                            let offset = gesture.last.y - start.y;
                            dismiss = matches!(event, Event::Touch(TouchEvent::FingerLifted { .. }))
                                && (offset > 72.0 || gesture.velocity > 650.0);
                        }
                        gesture.reset();
                    }
                }
                if was_dragging {
                    if dismiss {
                        shell.publish(self.on_dismiss.clone());
                    }
                    shell.capture_event();
                    return;
                }
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                return;
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

// ---------------------------------------------------------------------------
// Mobile overlay layers (action sheet, playlist picker, dialogs)
// ---------------------------------------------------------------------------

fn overlay_backdrop<'a>(app: &App, message: Message) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let scrim = if glass {
        t.glass.scrim
    } else {
        t.bg.mix(Rgba::rgb(0, 0, 0), 0.55).with_alpha(0.58)
    };
    button(space())
        .width(Fill)
        .height(Fill)
        .on_press(message)
        .padding(0)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(c(scrim))),
            text_color: Color::TRANSPARENT,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        })
        .into()
}

fn mobile_sheet_panel<'a>(
    app: &'a App,
    content: Element<'a, Message>,
    padding: iced::Padding,
) -> Element<'a, Message> {
    let mode = app.settings.ui_mode;
    let radius = if mode == UiMode::Glass { 26.0 } else { 0.0 };
    container(frosted_surface(app, content, radius, padding))
        .width(Fill)
        .into()
}

fn sheet_drag_handle<'a>(app: &'a App) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    container(space())
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(4.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass {
                t.glass.text_muted.with_alpha(0.5)
            } else {
                t.border_bright.with_alpha(0.5)
            }))),
            border: Border {
                radius: if glass { 999.0.into() } else { 0.0.into() },
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

fn sheet_action_button<'a>(
    app: &'a App,
    id: &str,
    icon_bytes: &'static [u8],
    label: impl Into<String>,
    action: crate::state::MobileContextAction,
    danger: bool,
    enabled: bool,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let label = label.into();
    let fg = if !enabled {
        if glass { g.text_muted.with_alpha(0.45) } else { t.text_dim }
    } else if danger {
        t.danger
    } else if glass {
        g.text_bright
    } else {
        t.text_bright
    };
    let content = container(
        row![
            icon(icon_bytes, 17.0, c(fg)),
            text(label)
                .size(if glass { 13.5 } else { 12.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(fg))
                .wrapping(Wrapping::None),
        ]
        .spacing(11)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding(iced::Padding {
        top: if glass { 10.0 } else { 8.0 },
        right: 10.0,
        bottom: if glass { 10.0 } else { 8.0 },
        left: 10.0,
    });
    let _ = id;
    button(content)
        .width(Fill)
        .padding(0)
        .on_press_maybe(if enabled { Some(Message::MobileContextAction(action)) } else { None })
        .style(move |_, status| {
            let pressed = matches!(status, button::Status::Pressed | button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if pressed && enabled {
                    c(if glass { g.row_hover } else { t.hover })
                } else {
                    Color::TRANSPARENT
                })),
                text_color: c(fg),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: if glass { 12.0.into() } else { 0.0.into() },
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

fn track_source_name(track: &crate::backend::models::track::Track) -> String {
    match track.source.as_str() {
        "local" => "Local audio".to_string(),
        "imported" => "Imported audio".to_string(),
        "youtube" => "YouTube Music".to_string(),
        "cloud" => "Cloud".to_string(),
        other => other.to_string(),
    }
}

fn mobile_menu_info(app: &App, menu: &crate::state::MobileContextMenuState) -> (String, String, String, u64, bool, Option<String>) {
    if let Some(track) = app.tracks.iter().find(|t| t.id == menu.track_id) {
        let album = track
            .album
            .clone()
            .filter(|album| !album.trim().is_empty())
            .unwrap_or_else(|| track_source_name(track));
        return (
            track.title.clone(),
            track.author.clone(),
            album,
            track.duration,
            true,
            track.file_path.clone(),
        );
    }
    if let Some(result) = app
        .search_results
        .as_ref()
        .and_then(|results| results.iter().find(|r| r.id == menu.track_id))
    {
        return (
            result.title.clone(),
            result.author.clone(),
            result.album.clone().unwrap_or_else(|| "Search result".to_string()),
            result.duration,
            false,
            None,
        );
    }
    if let Some(track) = app.current.as_ref().filter(|t| t.id == menu.track_id) {
        return (
            track.title.clone(),
            track.author.clone(),
            track
                .album
                .clone()
                .unwrap_or_else(|| track_source_name(track)),
            track.duration,
            true,
            track.file_path.clone(),
        );
    }
    ("Unknown track".to_string(), String::new(), String::new(), 0, false, None)
}

fn mobile_track_menu_layer(app: &App) -> Element<'_, Message> {
    let Some(menu) = app.mobile_context_menu.as_ref() else {
        return event_barrier(space());
    };
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let (title, artist, album, duration, in_library, file_path) = mobile_menu_info(app, menu);
    let liked = in_library && app.is_track_liked(&menu.track_id);
    let has_file = file_path.is_some();
    let in_playlist = menu.source == ContextSource::Playlist && menu.playlist_id.is_some();
    let in_queue = menu.source == ContextSource::Queue && menu.queue_entry_id.is_some();
    let source_label = match menu.source {
        ContextSource::Home => "Home",
        ContextSource::Library => "Library",
        ContextSource::Playlist => "Playlist",
        ContextSource::Search => "Search",
        ContextSource::Queue => "Queue",
    };
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let content_w = screen_w - H_PAD * 2.0 - 24.0;
    let title_fit = fit_text(&title, content_w - 58.0, if glass { 15.0 } else { 13.5 }, !glass);
    let artist_fit = fit_text(
        &if artist.trim().is_empty() { album.clone() } else { format!("{artist} · {album}") },
        content_w - 58.0,
        if glass { 11.5 } else { 10.5 },
        !glass,
    );
    let header = row![
        art_tile(app, Some(&menu.track_id), 46.0, 12.0),
        column![
            text(title_fit)
                .size(if glass { 15.0 } else { 13.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright }))
                .wrapping(Wrapping::None),
            text(artist_fit)
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::None),
            text(format!("{} · {}", source_label, format_duration(duration)))
            .size(if glass { 10.0 } else { 9.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted.with_alpha(0.8) } else { t.text_dim }))
            .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut actions: Vec<Element<'_, Message>> = Vec::new();
    if in_library {
        actions.push(sheet_action_button(
            app,
            "m-like",
            icons::HEART,
            if liked { "Unlike (remove from Liked)" } else { "Like (add to Liked)" },
            crate::state::MobileContextAction::Like,
            false,
            true,
        ));
    }
    actions.push(sheet_action_button(
        app,
        "m-play",
        icons::PLAY_FILLED,
        if in_library || menu.source == ContextSource::Search { "Play" } else { "Play" },
        crate::state::MobileContextAction::Play,
        false,
        in_library || menu.source == ContextSource::Search,
    ));
    if in_library {
        actions.push(sheet_action_button(
            app,
            "m-play-next",
            icons::SKIP_FORWARD,
            "Play Next",
            crate::state::MobileContextAction::PlayNext,
            false,
            true,
        ));
        actions.push(sheet_action_button(
            app,
            "m-add-queue",
            icons::PLUS,
            "Add to Queue",
            crate::state::MobileContextAction::AddToQueue,
            false,
            true,
        ));
        actions.push(sheet_action_button(
            app,
            "m-add-playlist",
            icons::LIST_MUSIC,
            "Add to Playlist…",
            crate::state::MobileContextAction::AddToPlaylist,
            false,
            true,
        ));
    }
    if in_playlist {
        actions.push(sheet_action_button(
            app,
            "m-remove-playlist",
            icons::TRASH,
            "Remove from this Playlist",
            crate::state::MobileContextAction::RemoveFromPlaylist,
            true,
            true,
        ));
    }
    if in_queue {
        actions.push(sheet_action_button(
            app,
            "m-remove-queue",
            icons::X,
            "Remove from Queue",
            crate::state::MobileContextAction::RemoveFromQueue,
            true,
            true,
        ));
    }
    actions.push(sheet_action_button(
        app,
        "m-details",
        icons::AUDIO_LINES,
        "Track Details / Audio Quality",
        crate::state::MobileContextAction::Details,
        false,
        true,
    ));
    if has_file {
        actions.push(sheet_action_button(
            app,
            "m-file-info",
            icons::FOLDER_OPEN,
            "File Info / Location",
            crate::state::MobileContextAction::FileInfo,
            false,
            true,
        ));
    }
    if !title.trim().is_empty() {
        actions.push(sheet_action_button(
            app,
            "m-share",
            icons::EXTERNAL_LINK,
            "Share Title & Artist",
            crate::state::MobileContextAction::ShareTitleArtist,
            false,
            true,
        ));
        actions.push(sheet_action_button(
            app,
            "m-copy",
            icons::COPY,
            "Copy Title – Artist",
            crate::state::MobileContextAction::CopyTitleArtist,
            false,
            true,
        ));
    }
    if in_library {
        actions.push(sheet_action_button(
            app,
            "m-remove-library",
            icons::TRASH,
            "Remove from Library…",
            crate::state::MobileContextAction::RemoveFromLibrary,
            true,
            true,
        ));
    }
    let _ = duration;
    let max_list_h = (app.window_size.height * 0.52).clamp(210.0, 430.0);
    let list_h = (actions.len() as f32 * 46.0).clamp(46.0, max_list_h);
    let action_list = mscroll(
        column(actions).spacing(1).width(Fill),
        t,
        mode,
    )
    .height(Length::Fixed(list_h))
    .width(Fill);
    let sheet_content = column![
        container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
        header,
        container(space()).height(Length::Fixed(4.0)),
        action_list,
    ]
    .spacing(8)
    .width(Fill);
    let sheet = event_barrier(swipe_dismiss(
        mobile_sheet_panel(
            app,
            sheet_content.into(),
            iced::Padding {
                top: 10.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
        ),
        app,
        Message::CloseMobileContextMenu,
    ));
    let popup_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(app.anim_value("mobile:context-menu").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let layer = stack(vec![
        overlay_backdrop(app, Message::CloseMobileContextMenu),
        column![
            space().height(Fill),
            container(sheet)
                .width(Fill)
                .padding(iced::Padding {
                    top: 0.0,
                    right: insets.right + H_PAD,
                    bottom: insets.bottom + 10.0 + (1.0 - popup_t) * 24.0,
                    left: insets.left + H_PAD,
                }),
        ]
        .width(Fill)
        .height(Fill)
        .into(),
    ])
    .width(Fill)
    .height(Fill);
    event_barrier(layer)
}

fn mobile_playlist_picker_layer(app: &App) -> Element<'_, Message> {
    let Some(track_id) = app.playlist_picker_track.as_ref() else {
        return event_barrier(space());
    };
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let (title, artist) = app.mobile_track_title_artist(track_id);
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let content_w = (screen_w - H_PAD * 2.0 - 24.0).max(220.0);
    let header = column![
        text(if glass { "Add to Playlist" } else { "> ADD TO PLAYLIST" })
            .size(if glass { 16.0 } else { 13.5 })
            .font(ui_weight(mode, iced::font::Weight::Bold))
            .color(c(if glass { g.text_bright } else { t.text_bright })),
        text(fit_text(
            &if artist.trim().is_empty() { title.clone() } else { format!("{title} · {artist}") },
            content_w - 20.0,
            if glass { 12.0 } else { 11.0 },
            !glass,
        ))
        .size(if glass { 12.0 } else { 11.0 })
        .font(ui_regular(mode))
        .color(c(if glass { g.text_muted } else { t.text_muted }))
        .wrapping(Wrapping::None),
    ]
    .spacing(3)
    .width(Fill);
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    if app.playlists.is_empty() {
        rows.push(
            text(if glass {
                "No playlists yet. Create one below."
            } else {
                "> no playlists yet — create one below"
            })
            .size(if glass { 12.0 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .into(),
        );
    }
    for playlist in &app.playlists {
        let label = fit_text(
            &format!("{}  ·  {}", playlist.name, count_text(playlist.track_ids.len(), "track", "tracks")),
            content_w - 26.0,
            if glass { 13.0 } else { 12.0 },
            !glass,
        );
        let btn = button(
            container(
                row![
                    icon(icons::LIST_MUSIC, 16.0, c(if glass { g.accent } else { t.border_bright })),
                    text(label)
                        .size(if glass { 13.0 } else { 12.0 })
                        .font(ui_weight(mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text_bright } else { t.text_bright }))
                        .wrapping(Wrapping::None)
                        .width(Fill),
                    icon(icons::PLUS, 15.0, c(if glass { g.accent } else { t.border_bright })),
                ]
                .spacing(9)
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .width(Fill)
            .padding(iced::Padding {
                top: 9.0,
                right: 10.0,
                bottom: 9.0,
                left: 10.0,
            }),
        )
        .width(Fill)
        .padding(0)
        .on_press(Message::AddTrackToPlaylist {
            playlist_id: playlist.id.clone(),
            track_id: track_id.clone(),
        })
        .style(move |_, status| {
            let pressed = matches!(status, button::Status::Pressed | button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if pressed {
                    c(if glass { g.row_hover } else { t.hover })
                } else {
                    Color::TRANSPARENT
                })),
                text_color: c(t.text),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: if glass { 12.0.into() } else { 0.0.into() },
                },
                shadow: Shadow::default(),
                snap: true,
            }
        });
        rows.push(btn.into());
    }
    let row_count = rows.len().max(1);
    let list = mscroll(column(rows).spacing(2).width(Fill), t, mode)
        .height(Length::Fixed(
            (row_count as f32 * 44.0).clamp(44.0, (app.window_size.height * 0.34).clamp(120.0, 280.0)),
        ))
        .width(Fill);
    let can_create = !app.add_menu_new_name.trim().is_empty();
    let create_input = text_input(
        if glass { "New playlist name…" } else { "> new playlist name" },
        &app.add_menu_new_name,
    )
    .id("mobile-picker-new-playlist")
    .on_input(Message::AddMenuNewNameChanged)
    .on_submit(Message::CreatePlaylistAndAdd(track_id.clone()))
    .padding(iced::Padding {
        top: 9.0,
        right: 10.0,
        bottom: 9.0,
        left: 10.0,
    })
    .size(if glass { 13.0 } else { 12.0 })
    .font(ui_regular(mode))
    .style(field_input_style(t, mode))
    .width(Fill);
    let create_btn = action_button(
        app,
        "picker-create-add",
        Some(icons::PLUS),
        if glass { "Create & Add" } else { "[ CREATE & ADD ]" },
        mode_variant(glass, false, true),
        Fill,
        can_create,
        if can_create {
            Some(Message::CreatePlaylistAndAdd(track_id.clone()))
        } else {
            None
        },
    );
    let create_row = row![
        container(create_input).width(FillPortion(3)),
        container(create_btn).width(FillPortion(2)),
    ]
    .spacing(7)
    .align_y(Alignment::Center)
    .width(Fill);
    let sheet_content = column![
        container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
        header,
        list,
        create_row,
    ]
    .spacing(9)
    .width(Fill);
    let sheet = event_barrier(swipe_dismiss(
        mobile_sheet_panel(
            app,
            sheet_content.into(),
            iced::Padding {
                top: 10.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
        ),
        app,
        Message::ClosePlaylistPicker,
    ));
    let popup_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(app.anim_value("mobile:picker").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let layer = stack(vec![
        overlay_backdrop(app, Message::ClosePlaylistPicker),
        column![
            space().height(Fill),
            container(sheet)
                .width(Fill)
                .padding(iced::Padding {
                    top: 0.0,
                    right: insets.right + H_PAD,
                    bottom: insets.bottom + 10.0 + (1.0 - popup_t) * 24.0,
                    left: insets.left + H_PAD,
                }),
        ]
        .width(Fill)
        .height(Fill)
        .into(),
    ])
    .width(Fill)
    .height(Fill);
    event_barrier(layer)
}

fn mobile_dialog_layer(app: &App) -> Element<'_, Message> {
    let Some(dialog) = app.mobile_dialog.as_ref() else {
        return event_barrier(space());
    };
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let card_w = (screen_w - 40.0).clamp(260.0, 420.0);
    let card: Element<'_, Message> = match &dialog.kind {
        crate::state::MobileDialogKind::CreatePlaylist
        | crate::state::MobileDialogKind::RenamePlaylist { .. } => {
            let editing = matches!(dialog.kind, crate::state::MobileDialogKind::RenamePlaylist { .. });
            let heading = if editing {
                if glass { "Rename Playlist" } else { "> RENAME PLAYLIST" }
            } else if glass {
                "Create Playlist"
            } else {
                "> CREATE PLAYLIST"
            };
            let input = text_input(
                if glass { "Playlist name…" } else { "> playlist name" },
                &dialog.name,
            )
            .id("mobile-dialog-name")
            .on_input(Message::MobileDialogNameChanged)
            .on_submit(Message::MobileDialogSubmit)
            .padding(iced::Padding {
                top: 11.0,
                right: 10.0,
                bottom: 11.0,
                left: 10.0,
            })
            .size(if glass { 14.0 } else { 13.0 })
            .font(ui_regular(mode))
            .style(field_input_style(t, mode))
            .width(Fill);
            let mut body = column![
                container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
                text(heading)
                    .size(if glass { 17.0 } else { 14.5 })
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
                input,
            ]
            .spacing(11)
            .width(Fill);
            if let Some(error) = &dialog.error {
                body = body.push(
                    text(error.clone())
                        .size(if glass { 11.5 } else { 10.5 })
                        .font(ui_regular(mode))
                        .color(c(t.danger))
                        .wrapping(Wrapping::Word),
                );
            }
            let save_label = if editing {
                if glass { "Save Name" } else { "[ SAVE NAME ]" }
            } else if glass {
                "Create"
            } else {
                "[ CREATE ]"
            };
            let buttons = row![
                container(action_button(
                    app,
                    "dialog-cancel",
                    None,
                    if glass { "Cancel" } else { "[ CANCEL ]" },
                    mode_variant(glass, false, false),
                    Fill,
                    true,
                    Some(Message::MobileDialogClose),
                ))
                .width(FillPortion(1)),
                container(action_button(
                    app,
                    "dialog-submit",
                    Some(icons::CHECK),
                    save_label,
                    mode_variant(glass, false, true),
                    Fill,
                    !dialog.name.trim().is_empty(),
                    if dialog.name.trim().is_empty() {
                        None
                    } else {
                        Some(Message::MobileDialogSubmit)
                    },
                ))
                .width(FillPortion(1)),
            ]
            .spacing(8)
            .width(Fill);
            body = body.push(buttons);
            mobile_sheet_panel(
                app,
                body.into(),
                iced::Padding {
                    top: 12.0,
                    right: 14.0,
                    bottom: 14.0,
                    left: 14.0,
                },
            )
        }
        crate::state::MobileDialogKind::DeletePlaylist { name, .. } => {
            let body = column![
                container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
                text(if glass { "Delete Playlist?" } else { "> DELETE PLAYLIST?" })
                    .size(if glass { 17.0 } else { 14.5 })
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
                text(format!("Delete '{name}'? This cannot be undone."))
                    .size(if glass { 12.5 } else { 11.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::Word),
                row![
                    container(action_button(
                        app,
                        "dialog-cancel",
                        None,
                        if glass { "Cancel" } else { "[ CANCEL ]" },
                        mode_variant(glass, false, false),
                        Fill,
                        true,
                        Some(Message::MobileDialogClose),
                    ))
                    .width(FillPortion(1)),
                    container(action_button(
                        app,
                        "dialog-delete",
                        Some(icons::TRASH),
                        if glass { "Delete Playlist" } else { "[ DELETE ]" },
                        ButtonKind::Danger,
                        Fill,
                        true,
                        Some(Message::MobileDialogSubmit),
                    ))
                    .width(FillPortion(1)),
                ]
                .spacing(8)
                .width(Fill),
            ]
            .spacing(11)
            .width(Fill);
            mobile_sheet_panel(
                app,
                body.into(),
                iced::Padding {
                    top: 12.0,
                    right: 14.0,
                    bottom: 14.0,
                    left: 14.0,
                },
            )
        }
        crate::state::MobileDialogKind::RemoveTrackConfirm { title, .. } => {
            let body = column![
                container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
                text(if glass { "Remove from Library?" } else { "> REMOVE FROM LIBRARY?" })
                    .size(if glass { 17.0 } else { 14.5 })
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
                text(format!(
                    "Remove '{title}' from your library and all playlists? The local file is not deleted."
                ))
                .size(if glass { 12.5 } else { 11.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
                row![
                    container(action_button(
                        app,
                        "dialog-cancel",
                        None,
                        if glass { "Cancel" } else { "[ CANCEL ]" },
                        mode_variant(glass, false, false),
                        Fill,
                        true,
                        Some(Message::MobileDialogClose),
                    ))
                    .width(FillPortion(1)),
                    container(action_button(
                        app,
                        "dialog-remove",
                        Some(icons::TRASH),
                        if glass { "Remove Track" } else { "[ REMOVE ]" },
                        ButtonKind::Danger,
                        Fill,
                        true,
                        Some(Message::MobileDialogSubmit),
                    ))
                    .width(FillPortion(1)),
                ]
                .spacing(8)
                .width(Fill),
            ]
            .spacing(11)
            .width(Fill);
            mobile_sheet_panel(
                app,
                body.into(),
                iced::Padding {
                    top: 12.0,
                    right: 14.0,
                    bottom: 14.0,
                    left: 14.0,
                },
            )
        }
        crate::state::MobileDialogKind::TrackDetails { track_id, show_location } => {
            let track = app.tracks.iter().find(|t| t.id == *track_id);
            let search = app.search_results.as_ref().and_then(|results| {
                results.iter().find(|r| r.id == *track_id)
            });
            let title = track
                .map(|t| t.title.clone())
                .or_else(|| search.map(|r| r.title.clone()))
                .or_else(|| app.current.as_ref().filter(|t| t.id == *track_id).map(|t| t.title.clone()))
                .unwrap_or_else(|| "Unknown track".to_string());
            let artist = track
                .map(|t| t.author.clone())
                .or_else(|| search.map(|r| r.author.clone()))
                .or_else(|| app.current.as_ref().filter(|t| t.id == *track_id).map(|t| t.author.clone()))
                .unwrap_or_default();
            let album = track
                .and_then(|t| t.album.clone())
                .or_else(|| search.and_then(|r| r.album.clone()))
                .unwrap_or_else(|| "—".to_string());
            let duration = track
                .map(|t| t.duration)
                .or_else(|| search.map(|r| r.duration))
                .or_else(|| app.current.as_ref().filter(|t| t.id == *track_id).map(|t| t.duration))
                .unwrap_or(0);
            let source = track
                .map(track_source_name)
                .unwrap_or_else(|| if search.is_some() { "Search result".to_string() } else { "Unknown".to_string() });
            let file_path = track
                .and_then(|t| t.file_path.clone())
                .or_else(|| app.current.as_ref().filter(|t| t.id == *track_id).and_then(|t| t.file_path.clone()));
            let file_size = file_path
                .as_ref()
                .and_then(|path| std::fs::metadata(path).ok())
                .map(|meta| {
                    let bytes = meta.len() as f64;
                    if bytes >= 1024.0 * 1024.0 {
                        format!("{:.2} MB", bytes / (1024.0 * 1024.0))
                    } else {
                        format!("{:.1} KB", bytes / 1024.0)
                    }
                })
                .unwrap_or_else(|| "—".to_string());
            let detail_row = |label: &'static str, value: String| -> Element<'_, Message> {
                row![
                    text(label)
                        .size(if glass { 11.5 } else { 10.5 })
                        .font(ui_regular(mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted }))
                        .width(Length::Fixed(84.0)),
                    text(value)
                        .size(if glass { 12.5 } else { 11.5 })
                        .font(ui_weight(mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text_bright } else { t.text_bright }))
                        .wrapping(Wrapping::Word)
                        .width(Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Start)
                .width(Fill)
                .into()
            };
            let mut details = column![
                container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
                row![
                    art_tile(app, Some(track_id), 54.0, 14.0),
                    column![
                        text(fit_text(&title, card_w - 120.0, if glass { 16.0 } else { 14.0 }, !glass))
                            .size(if glass { 16.0 } else { 14.0 })
                            .font(ui_weight(mode, iced::font::Weight::Bold))
                            .color(c(if glass { g.text_bright } else { t.text_bright }))
                            .wrapping(Wrapping::None),
                        text(fit_text(&artist, card_w - 120.0, if glass { 12.0 } else { 11.0 }, !glass))
                            .size(if glass { 12.0 } else { 11.0 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_muted }))
                            .wrapping(Wrapping::None),
                    ]
                    .spacing(3)
                    .width(Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Fill),
                detail_row("Title", title),
                detail_row("Artist", if artist.trim().is_empty() { "—".to_string() } else { artist }),
                detail_row("Album", album),
                detail_row("Duration", format_duration(duration)),
                detail_row("Source", source),
                detail_row("File size", file_size),
                detail_row(
                    if *show_location { "File location" } else { "File path" },
                    file_path.clone().unwrap_or_else(|| "—".to_string()),
                ),
            ]
            .spacing(7)
            .width(Fill);
            details = details.push(action_button(
                app,
                "details-close",
                None,
                if glass { "Close" } else { "[ CLOSE ]" },
                mode_variant(glass, false, true),
                Fill,
                true,
                Some(Message::MobileDialogClose),
            ));
            mobile_sheet_panel(
                app,
                details.into(),
                iced::Padding {
                    top: 12.0,
                    right: 14.0,
                    bottom: 14.0,
                    left: 14.0,
                },
            )
        }
    };
    let popup_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(app.anim_value("mobile:dialog").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let card = event_barrier(card);
    let layer = stack(vec![
        overlay_backdrop(app, Message::MobileDialogClose),
        container(card)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .padding(iced::Padding {
                top: insets.top + 16.0 + (1.0 - popup_t) * 18.0,
                right: insets.right + 18.0,
                bottom: insets.bottom + 16.0,
                left: insets.left + 18.0,
            })
            .into(),
    ])
    .width(Fill)
    .height(Fill);
    event_barrier(layer)
}

fn mobile_csv_import_layer(app: &App) -> Element<'_, Message> {
    let Some(state) = app.mobile_csv_import.as_ref() else {
        return event_barrier(space());
    };
    if !state.sheet_open {
        return event_barrier(space());
    }
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let content_w = (screen_w - H_PAD * 2.0 - 24.0).max(220.0);
    let ytdlp_ready = app.deps_status.installed
        || app.ytdlp_status.as_ref().map(|s| s.available).unwrap_or(false)
        || crate::backend::android_deps::installed_archive(&app.paths).is_some();
    let total_tasks = state.tasks.len();
    let done_tasks = state
        .tasks
        .iter()
        .filter(|task| matches!(task.status, crate::state::MobileCsvTaskStatus::Completed | crate::state::MobileCsvTaskStatus::Failed))
        .count();
    let remaining = state
        .tasks
        .iter()
        .filter(|task| task.status != crate::state::MobileCsvTaskStatus::Completed)
        .count();
    let row_text = |label: &'static str, value: String, accent: bool| -> Element<'_, Message> {
        row![
            text(label)
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .width(Fill),
            text(value)
                .size(if glass { 13.0 } else { 12.0 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if accent {
                    if glass { g.accent } else { t.border_bright }
                } else if glass {
                    g.text_bright
                } else {
                    t.text_bright
                })),
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    };
    let mut body = column![
        container(sheet_drag_handle(app)).width(Fill).center_x(Fill),
        text(if glass { "CSV Playlist Import" } else { "> CSV PLAYLIST IMPORT" })
            .size(if glass { 17.0 } else { 14.5 })
            .font(ui_weight(mode, iced::font::Weight::Bold))
            .color(c(if glass { g.text_bright } else { t.text_bright })),
        row_text(
            "Playlists created / updated",
            format!("{} / {}", state.created_playlists, state.updated_playlists),
            false,
        ),
        row_text("Matched locally", state.matched_local.to_string(), false),
        row_text("Missing YouTube tracks", total_tasks.to_string(), total_tasks > 0),
        row_text("Non-YouTube / local skipped", state.skipped_local.to_string(), false),
    ]
    .spacing(8)
    .width(Fill);

    if !state.skipped_examples.is_empty() {
        body = body.push(
            text(format!(
                "Skipped local entries: {}",
                state.skipped_examples.join("; ")
            ))
            .size(if glass { 10.5 } else { 9.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
        );
    }

    if let Some(error) = &state.last_error {
        body = body.push(
            text(error.clone())
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(t.danger))
                .wrapping(Wrapping::Word),
        );
    }

    if state.running {
        let current_title = state
            .current_video
            .as_ref()
            .and_then(|video_id| state.tasks.iter().find(|task| &task.video_id == video_id))
            .map(|task| task.title.clone())
            .unwrap_or_else(|| "Preparing…".to_string());
        let step = done_tasks.saturating_add(1).min(total_tasks.max(1));
        body = body.push(
            text(format!(
                "Downloading {} / {}: {}",
                step,
                total_tasks,
                fit_text(&current_title, content_w - 40.0, if glass { 12.0 } else { 11.0 }, !glass)
            ))
            .size(if glass { 12.0 } else { 11.0 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright }))
            .wrapping(Wrapping::None),
        );
        body = body.push(activity_bar(app, content_w - 4.0, 4.0));
        body = body.push(
            text(format!(
                "{} downloaded · {} failed · {} remaining",
                state.succeeded, state.failed, remaining
            ))
            .size(if glass { 11.0 } else { 10.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        );
        body = body.push(action_button(
            app,
            "csv-cancel-downloads",
            Some(icons::X),
            if glass { "Cancel Downloads" } else { "[ CANCEL ]" },
            ButtonKind::Danger,
            Fill,
            true,
            Some(Message::MobileCsvCancelDownloads),
        ));
    } else if total_tasks == 0 || (state.finished && remaining == 0) {
        if total_tasks > 0 {
            body = body.push(
                text(format!(
                    "{} downloaded · {} failed",
                    state.succeeded, state.failed
                ))
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            );
        }
        body = body.push(action_button(
            app,
            "csv-done",
            Some(icons::CHECK),
            if glass { "Done" } else { "[ DONE ]" },
            mode_variant(glass, false, true),
            Fill,
            true,
            Some(Message::MobileCsvSkip),
        ));
    } else if !ytdlp_ready {
        body = body.push(
            text(if glass {
                "yt-dlp is not installed. Open Marketplace → Plugins → yt-dlp → Install dependencies to download missing YouTube tracks."
            } else {
                "> yt-dlp not installed — marketplace → plugins → yt-dlp → install dependencies"
            })
            .size(if glass { 11.5 } else { 10.5 })
            .font(ui_regular(mode))
            .color(c(t.danger))
            .wrapping(Wrapping::Word),
        );
        body = body.push(row![
            container(action_button(
                app,
                "csv-skip",
                None,
                if glass { "Skip for now" } else { "[ SKIP ]" },
                mode_variant(glass, false, false),
                Fill,
                true,
                Some(Message::MobileCsvSkip),
            ))
            .width(FillPortion(1)),
            container(action_button(
                app,
                "csv-open-settings",
                Some(icons::STORE),
                if glass { "Open Marketplace" } else { "[ MARKETPLACE ]" },
                mode_variant(glass, false, true),
                Fill,
                true,
                Some(Message::MobileCsvGoSettings),
            ))
            .width(FillPortion(1)),
        ]
        .spacing(8)
        .width(Fill));
    } else if state.finished || state.cancelled {
        body = body.push(
            text(format!(
                "{} downloaded · {} failed · {} remaining",
                state.succeeded, state.failed, remaining
            ))
            .size(if glass { 11.5 } else { 10.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        );
        body = body.push(row![
            container(action_button(
                app,
                "csv-close",
                None,
                if glass { "Done" } else { "[ DONE ]" },
                mode_variant(glass, false, false),
                Fill,
                true,
                Some(Message::MobileCsvSkip),
            ))
            .width(FillPortion(1)),
            container(action_button(
                app,
                "csv-retry",
                Some(icons::DOWNLOAD),
                if glass {
                    format!("Retry remaining ({remaining})")
                } else {
                    format!("[ RETRY {} ]", remaining)
                },
                mode_variant(glass, false, true),
                Fill,
                true,
                Some(Message::MobileCsvStartDownloads),
            ))
            .width(FillPortion(1)),
        ]
        .spacing(8)
        .width(Fill));
    } else {
        body = body.push(row![
            container(action_button(
                app,
                "csv-skip",
                None,
                if glass { "Skip for now" } else { "[ SKIP ]" },
                mode_variant(glass, false, false),
                Fill,
                true,
                Some(Message::MobileCsvSkip),
            ))
            .width(FillPortion(1)),
            container(action_button(
                app,
                "csv-download-missing",
                Some(icons::DOWNLOAD),
                if glass {
                    format!("Download missing ({total_tasks})")
                } else {
                    format!("[ DOWNLOAD MISSING ({total_tasks}) ]")
                },
                mode_variant(glass, false, true),
                Fill,
                true,
                Some(Message::MobileCsvStartDownloads),
            ))
            .width(FillPortion(1)),
        ]
        .spacing(8)
        .width(Fill));
    }
    let sheet_content = body.width(Fill);
    let sheet = event_barrier(swipe_dismiss(
        mobile_sheet_panel(
            app,
            sheet_content.into(),
            iced::Padding {
                top: 10.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
        ),
        app,
        Message::MobileCsvSkip,
    ));
    let layer = stack(vec![
        overlay_backdrop(app, Message::MobileCsvSkip),
        column![
            space().height(Fill),
            container(sheet)
                .width(Fill)
                .padding(iced::Padding {
                    top: 0.0,
                    right: insets.right + H_PAD,
                    bottom: insets.bottom + 10.0,
                    left: insets.left + H_PAD,
                }),
        ]
        .width(Fill)
        .height(Fill)
        .into(),
    ])
    .width(Fill)
    .height(Fill);
    event_barrier(layer)
}

// ---------------------------------------------------------------------------
// Root view and layers
// ---------------------------------------------------------------------------

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let insets = app.safe_insets;
    let total_h = app.window_size.height.max(640.0);

    let base = mobile_scene(app);
    let mut layers: Vec<Element<'_, Message>> = vec![base];

    let now_t = anim(app, "mobile:nowplaying");
    let drag = app.anim_value("mobile:sheet-drag").max(0.0);
    if app.mobile_now_playing || now_t > 0.004 {
        // Keep the layer count stable while dragging; backdrop dims with the
        // open animation and drag progress.
        let eased = crate::state::ease_out_cubic(now_t.clamp(0.0, 1.0));
        let alpha = (eased * 0.42 + drag / total_h * 0.40).clamp(0.0, 0.68);
        layers.push(event_barrier(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.0, 0.0, 0.0, alpha,
                    ))),
                    ..Default::default()
                }),
        ));
        let offset = (1.0 - eased) * total_h + drag;
        let sheet = now_playing_layer(app, eased, offset, total_h);
        layers.push(event_barrier(sheet));
    }

    let remote_t = anim(app, "mobile:remote");
    let remote_drag = app.anim_value("mobile:sheet-drag").max(0.0);
    if app.mobile_remote_open || remote_t > 0.004 {
        let eased = crate::state::ease_out_cubic(remote_t.clamp(0.0, 1.0));
        let alpha = (eased * 0.42 + remote_drag / total_h * 0.40).clamp(0.0, 0.68);
        layers.push(event_barrier(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.0, 0.0, 0.0, alpha,
                    ))),
                    ..Default::default()
                }),
        ));
        let offset = (1.0 - eased) * total_h + remote_drag;
        layers.push(event_barrier(remote_overlay_layer(app, eased, offset, total_h)));
    }

    if app.mobile_context_menu.is_some() {
        layers.push(mobile_track_menu_layer(app));
    }
    if app.playlist_picker_track.is_some() {
        layers.push(mobile_playlist_picker_layer(app));
    }
    if app.mobile_dialog.is_some() {
        layers.push(mobile_dialog_layer(app));
    }
    if app
        .mobile_csv_import
        .as_ref()
        .map(|state| state.sheet_open)
        .unwrap_or(false)
    {
        layers.push(mobile_csv_import_layer(app));
    }
    let whatsnew_t = anim(app, "mobile:whatsnew");
    if app.changelog.open || whatsnew_t > 0.004 {
        layers.push(mobile_whatsnew_layer(app));
    }

    if let Some(toast) = app.toasts.last() {
        let id = toast.id;
        let message = toast.message.clone();
        let age_ms = toast.created.elapsed().as_millis() as u64;
        let (toast_offset, toast_alpha) =
            crate::state::toast_presentation(age_ms, app.settings.animations_enabled);
        let glass_toast = glass_mode(app);
        let icon_rgba = if glass_toast {
            t.glass.accent
        } else {
            t.border_bright
        }
        .with_alpha(toast_alpha);
        let text_rgba = if glass_toast {
            t.glass.text_bright
        } else {
            t.text_bright
        }
        .with_alpha(toast_alpha);
        let toast_card = container(
            row![
                icon(icons::SPARKLES, 15.0, c(icon_rgba)),
                text(message)
                    .size(12.5)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(text_rgba))
                    .wrapping(Wrapping::Word)
                    .width(Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(iced::Padding {
            top: if glass_toast { 10.0 } else { 8.0 } + toast_offset,
            right: if glass_toast { 12.0 } else { 10.0 },
            bottom: if glass_toast { 10.0 } else { 8.0 },
            left: if glass_toast { 12.0 } else { 10.0 },
        })
        .width(Fill)
        .style(move |_| {
            let mut s = panel_style(t, app.settings.ui_mode, false);
            if let Some(Background::Color(bg)) = s.background {
                s.background = Some(Background::Color(Color { a: bg.a * toast_alpha, ..bg }));
            }
            if let Some(color) = s.text_color {
                s.text_color = Some(Color { a: color.a * toast_alpha, ..color });
            }
            if glass_toast {
                s.border.radius = 16.0.into();
                s.border.color = c(t.glass.border_strong.with_alpha(toast_alpha));
                s.shadow = Shadow {
                    color: c(t.glass.shadow.with_alpha(t.glass.shadow.a * toast_alpha)),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                };
            }
            s
        });
        let dismissable = button(toast_card)
            .on_press(Message::DismissToast(id))
            .padding(0)
            .width(Fill)
            .style(|_, _| button::Style {
                background: None,
                text_color: Color::WHITE,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            });
        layers.push(
            column![
                event_barrier(
                    container(dismissable)
                        .padding(iced::Padding {
                            top: insets.top + 8.0,
                            right: insets.right + H_PAD,
                            bottom: 0.0,
                            left: insets.left + H_PAD,
                        })
                        .width(Fill)
                ),
                space().height(Fill),
            ]
            .width(Fill)
            .height(Fill)
            .into(),
        );
    }

    stack(layers).width(Fill).height(Fill).into()
}

fn mobile_scene(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let insets = app.safe_insets;
    let route_progress = crate::state::ease_out_cubic(app.route_anim_progress());
    let slide = if app.settings.animations_enabled {
        (1.0 - route_progress) * 8.0
    } else {
        0.0
    };
    let page: Element<'_, Message> = container(mobile_route(app))
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: slide,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into();

    let mut body = column![].width(Fill).height(Fill);
    body = body.push(container(page).width(Fill).height(Fill));
    let remote_target = app.is_remote_target() && app.remote_client.connected;
    let pill_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(anim(app, "mobile:pill").clamp(0.0, 1.0))
    } else if remote_target && !app.mobile_remote_open {
        1.0
    } else {
        0.0
    };
    if (remote_target && !app.mobile_remote_open) || pill_t > 0.004 {
        body = body.push(reveal_height(remote_device_pill(app), pill_t));
    }
    let show_mini = !app.mobile_remote_open
        && (if remote_target {
            app.remote_client.snapshot.is_some()
        } else {
            app.current.is_some()
        });
    let mini_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(anim(app, "mobile:mini").clamp(0.0, 1.0))
    } else if show_mini {
        1.0
    } else {
        0.0
    };
    if show_mini || mini_t > 0.004 {
        body = body.push(reveal_height(mini_player(app), mini_t));
    }
    body = body.push(bottom_nav(app));

    let content = container(body)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: insets.top,
            right: insets.right,
            bottom: insets.bottom,
            left: insets.left,
        });

    stack(vec![
        ambient_background(app, false),
        container(content).width(Fill).height(Fill).into(),
    ])
    .width(Fill)
    .height(Fill)
    .into()
}

fn mobile_route(app: &App) -> Element<'_, Message> {
    match &app.route {
        Route::Search => search_view(app),
        Route::Playlists => playlists_view(app),
        Route::Marketplace => mobile_marketplace_view(app),
        Route::Settings | Route::Developers => settings_view(app),
        Route::Home | Route::Library | Route::Track(_) => library_view(app),
    }
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

fn library_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let content_w = screen_w - H_PAD * 2.0;
    let filter = app.library_filter.trim().to_lowercase();
    let tracks: Vec<&crate::backend::models::track::Track> = app
        .tracks
        .iter()
        .filter(|track| {
            filter.is_empty()
                || track.title.to_lowercase().contains(&filter)
                || track.author.to_lowercase().contains(&filter)
        })
        .collect();

    let remote_connected = app.remote_client.connected;
    let count_label = count_text(app.tracks.len(), "track", "tracks");
    let pc_label = if glass {
        if remote_connected { "PC · On" } else { "PC Remote" }
    } else if remote_connected {
        "[ PC ON ]"
    } else {
        "[ PC ]"
    };
    let live_dot: Element<'_, Message> = if remote_connected {
        container(space())
            .width(Length::Fixed(8.0))
            .height(Length::Fixed(8.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(if glass { g.accent } else { t.border_bright }))),
                border: Border {
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                    ..Default::default()
                },
                shadow: Shadow {
                    color: c(if glass { g.accent_glow } else { t.border_bright.with_alpha(0.35) }),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 6.0,
                },
                ..Default::default()
            })
            .into()
    } else {
        space().width(0).into()
    };
    let title_row = row![
        icon(
            icons::LOGO_MARK_SVG,
            if glass { 22.0 } else { 18.0 },
            c(if glass { g.accent } else { t.border_bright })
        ),
        text(if glass { "Library" } else { "MUSIC LIBRARY" })
            .size(if glass { 21.0 } else { 16.0 })
            .font(ui_weight(mode, iced::font::Weight::Bold))
            .color(c(if glass { g.text_bright } else { t.text_bright }))
            .wrapping(Wrapping::None),
        text(count_label)
            .size(if glass { 10.5 } else { 10.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::None),
        space().width(Fill),
        live_dot,
        icon_button(
            app,
            "library-marketplace",
            icons::STORE,
            17.0,
            40.0,
            mode_variant(glass, false, false),
            true,
            app.route == Route::Marketplace,
            Some(Message::OpenMarketplacePlugins),
        ),
        action_button(
            app,
            "library-remote",
            Some(icons::GLOBE),
            pc_label,
            mode_variant(glass, remote_connected, false),
            Length::Shrink,
            true,
            Some(Message::MobileOpenRemote),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);
    let filter_field = search_field(
        app,
        "mobile-library-filter",
        if glass { "Filter library..." } else { "> filter tracks..." },
        &app.library_filter,
        Message::LibraryFilterChanged,
        None,
    );
    let import_label = if app.device_audio_scanning {
        if glass { "Importing…" } else { "[ ... ]" }
    } else if glass {
        "Import"
    } else {
        "[ IMPORT ]"
    };
    let filter_row = row![
        container(filter_field).width(Fill),
        action_button(
            app,
            "library-import",
            Some(icons::UPLOAD),
            import_label,
            mode_variant(glass, false, true),
            Length::Shrink,
            !app.device_audio_scanning,
            Some(Message::MobilePickAudio),
        ),
        action_button(
            app,
            "library-recover",
            Some(icons::REFRESH_CW),
            if glass { "Recover" } else { "[ REC ]" },
            mode_variant(glass, false, false),
            Length::Shrink,
            true,
            Some(Message::RecoverRequested),
        ),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .width(Fill);
    let header = panel_surface(
        app,
        column![title_row, filter_row].spacing(7).width(Fill).into(),
        iced::Padding {
            top: 9.0,
            right: 10.0,
            bottom: 9.0,
            left: 10.0,
        },
        if glass { 20.0 } else { 0.0 },
        false,
    );

    let art = 48.0_f32;
    let text_w = (content_w - ROW_PAD_H * 2.0 - art - 12.0 - 44.0 - 16.0).max(80.0);
    let mut list = column![].spacing(7).width(Fill);
    if tracks.is_empty() {
        let empty_icon = if glass { icons::LIBRARY } else { icons::SEARCH };
        let empty_title = if app.tracks.is_empty() {
            if glass { "Your library is empty" } else { "[ NO TRACKS INDEXED ]" }
        } else if glass {
            "No tracks match this filter"
        } else {
            "[ NO MATCHES ]"
        };
        let empty_sub = if app.tracks.is_empty() {
            if glass {
                "Import audio from your device or search YouTube to add music."
            } else {
                "> import audio or search youtube to populate the library"
            }
        } else if glass {
            "Try a different filter query."
        } else {
            "> adjust filter query"
        };
        list = list.push(
            panel_surface(
                app,
                column![
                    container(icon(empty_icon, 26.0, c(if glass { g.accent } else { t.text_muted })))
                        .padding(12)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(c(if glass {
                                g.accent_soft
                            } else {
                                t.input
                            }))),
                            border: Border {
                                color: c(if glass { g.border_strong } else { t.border }),
                                width: 1.0,
                                radius: if glass { 18.0.into() } else { 0.0.into() },
                            },
                            ..Default::default()
                        }),
                    text(empty_title)
                        .size(if glass { 16.0 } else { 13.0 })
                        .font(ui_weight(mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text_bright } else { t.text_bright }))
                        .align_x(Alignment::Center),
                    text(empty_sub)
                        .size(if glass { 12.5 } else { 11.0 })
                        .font(ui_regular(mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted }))
                        .align_x(Alignment::Center)
                        .wrapping(Wrapping::Word),
                ]
                .spacing(8)
                .align_x(Alignment::Center)
                .width(Fill)
                .into(),
                iced::Padding {
                    top: 22.0,
                    right: 18.0,
                    bottom: 22.0,
                    left: 18.0,
                },
                if glass { 22.0 } else { 0.0 },
                true,
            ),
        );
    }

    let mono = !glass;
    for track in tracks.into_iter().take(400) {
        let is_current = app.mobile_track_is_active(track);
        let is_playing = app.mobile_track_is_playing(track);
        let title = display_title(track);
        let title_fitted = fit_text(&title, text_w, if glass { 14.5 } else { 13.5 }, mono);
        let meta_raw = if track.author.trim().is_empty() {
            "Local audio".to_string()
        } else {
            format!("{} · {}", track.author, format_time(track.duration as f64))
        };
        let meta = fit_text(&meta_raw, text_w, 11.5, mono);
        let title_color = if glass { g.text_bright } else { t.text_bright };
        let muted_color = if glass { g.text_muted } else { t.text_muted };
        let mut info = row![
            art_tile(app, Some(&track.id), art, 12.0),
            column![
                text(title_fitted)
                    .size(if glass { 14.5 } else { 13.5 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(title_color))
                    .wrapping(Wrapping::None),
                text(meta)
                    .size(if glass { 11.5 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(muted_color))
                    .wrapping(Wrapping::None),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(11)
        .align_y(Alignment::Center)
        .width(Fill);
        let trailing: Element<'_, Message> = if is_current && is_playing {
            equalizer_bars(app, 16.0, 2.5, 2.0)
        } else {
            text(format_time(track.duration as f64))
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(muted_color))
                .into()
        };
        info = info.push(container(trailing).width(Length::Fixed(38.0)).align_x(Alignment::End));
        let row_id = format!("library-row-{}", track.id);
        let row_el = button(container(info).padding(iced::Padding {
            top: 7.0,
            right: ROW_PAD_H,
            bottom: 7.0,
            left: ROW_PAD_H,
        }))
        .padding(0)
        .width(Fill)
        .on_press(tap(row_id.clone(), Message::PlayTrack(track.id.clone())))
        .style(|_, _| button::Style {
            background: None,
            text_color: Color::WHITE,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });
        let row_style = row_style_for(app, &row_id, is_current);
        let row_card: Element<'_, Message> = container(row_el)
            .width(Fill)
            .style(move |_| row_style)
            .into();
        let row_card = long_press_wrap(
            row_card,
            app,
            row_id.clone(),
            Message::MobileOpenTrackMenu {
                track_id: track.id.clone(),
                source: ContextSource::Library,
                playlist_id: None,
                queue_entry_id: None,
            },
        );
        list = list.push(row_card);
    }

    let lib_col = column![header].spacing(10).width(Fill);
    let scroll_content = column![
        lib_col,
        list,
        space().height(8),
    ]
    .spacing(10)
    .width(Fill)
    .padding(iced::Padding {
        top: 6.0,
        right: H_PAD,
        bottom: 10.0,
        left: H_PAD,
    });

    mscroll(scroll_content, t, mode)
        .height(Fill)
        .width(Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Search & Download
// ---------------------------------------------------------------------------

fn search_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let content_w = screen_w - H_PAD * 2.0;
    let external = app.search_mode == SearchMode::External;
    let can_search = !app.search_loading && !app.search_query.trim().is_empty();

    let music_label = if glass { "YouTube Music" } else { "[ MUSIC ]" };
    let external_label = if glass {
        if app.settings.plugins.yt_dlp {
            "YouTube · yt-dlp"
        } else {
            "YouTube · off"
        }
    } else if app.settings.plugins.yt_dlp {
        "[ EXTERNAL / YT-DLP ]"
    } else {
        "[ EXTERNAL / OFF ]"
    };
    let modes = row![
        container(action_button(
            app,
            "search-mode-music",
            if glass { None } else { Some(icons::SEARCH) },
            music_label,
            mode_variant(glass, !external, false),
            Fill,
            !app.search_loading,
            Some(Message::SearchModeChanged(SearchMode::Music)),
        ))
        .width(FillPortion(1)),
        container(action_button(
            app,
            "search-mode-external",
            if glass { None } else { Some(icons::GLOBE) },
            external_label,
            mode_variant(glass, external, false),
            Fill,
            !app.search_loading,
            Some(Message::SearchModeChanged(SearchMode::External)),
        ))
        .width(FillPortion(1)),
    ]
    .spacing(8)
    .width(Fill);

    let subtitle = if glass {
        "YouTube Music search and optional yt-dlp downloads.".to_string()
    } else {
        "query youtube music / external yt-dlp".to_string()
    };
    let title = if glass { "Search & Download" } else { "Search" };
    let header_extra: Element<'_, Message> = column![
        modes,
        text(if glass {
            "External mode uses the verified runtime yt-dlp dependency. Nothing downloads until you tap the download button."
        } else {
            "> external mode: verified runtime yt-dlp. nothing downloads without explicit action."
        })
        .size(if glass { 11.5 } else { 10.5 })
        .font(ui_regular(mode))
        .color(c(if glass { g.text_muted } else { t.text_muted }))
        .wrapping(Wrapping::Word),
    ]
    .spacing(6)
    .width(Fill)
    .into();

    let search_input = search_field(
        app,
        "mobile-search-input",
        if external {
            if glass { "Search YouTube..." } else { "> search youtube..." }
        } else if glass {
            "Search YouTube Music..."
        } else {
            "> search youtube music..."
        },
        &app.search_query,
        Message::SearchQueryChanged,
        Some(Message::SearchSubmit),
    );
    let mut search_row_items: Vec<Element<'_, Message>> = vec![container(search_input).width(Fill).into()];
    if !app.search_query.is_empty() && !app.search_loading {
        search_row_items.push(icon_button(
            app,
            "search-clear",
            icons::X,
            16.0,
            44.0,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::SearchClearQuery),
        ));
    }
    let search_action: Element<'_, Message> = if app.search_loading {
        container(activity_dots(app, 18.0))
            .width(Length::Fixed(46.0))
            .height(Length::Fixed(46.0))
            .center_x(Length::Fixed(46.0))
            .center_y(Length::Fixed(46.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(if glass {
                    g.accent_soft
                } else {
                    t.input
                }))),
                border: Border {
                    color: c(if glass { g.accent } else { t.border_bright }),
                    width: 1.0,
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into()
    } else {
        icon_button(
            app,
            "search-submit",
            icons::SEARCH,
            19.0,
            46.0,
            mode_variant(glass, false, true),
            can_search,
            false,
            if can_search { Some(Message::SearchSubmit) } else { None },
        )
    };
    search_row_items.push(search_action);
    let search_row = row(search_row_items)
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill);

    let mut content = column![
        header_card(app, title, subtitle, Some(header_extra)),
        search_row,
    ]
    .spacing(10)
    .width(Fill);

    if external && !app.settings.plugins.yt_dlp {
        let notice = container(
            column![
                text(if glass {
                    "YouTube Downloader plugin is disabled."
                } else {
                    "[ PLUGIN DISABLED ]"
                })
                .size(if glass { 13.0 } else { 12.0 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(Rgba::rgb(253, 230, 138))),
                text(if glass {
                    "Enable the plugin or install the runtime yt-dlp dependency to search external sources."
                } else {
                    "> enable plugin or install yt-dlp dependency"
                })
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(Rgba::rgb(254, 243, 199)))
                .wrapping(Wrapping::Word),
                row![
                    action_button(
                        app,
                        "search-enable-ytdlp",
                        None,
                        if glass { "Enable plugin" } else { "[ ENABLE ]" },
                        mode_variant(glass, false, true),
                        Length::Shrink,
                        true,
                        Some(Message::TogglePlugin(PluginKind::YtDlp)),
                    ),
                    action_button(
                        app,
                        "search-install-deps",
                        Some(icons::PACKAGE),
                        if glass { "Open Marketplace" } else { "[ DEPS ]" },
                        mode_variant(glass, false, false),
                        Length::Shrink,
                        true,
                        Some(Message::OpenMarketplacePlugins),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(6)
            .width(Fill),
        )
        .padding(if glass { [12, 12] } else { [9, 10] })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(crate::theme::rgba_hex(
                "#451a03",
                if glass { 0.22 } else { 0.16 },
            )))),
            border: Border {
                color: c(crate::theme::hex("#78350f")),
                width: 1.0,
                radius: if glass { 16.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        });
        content = content.push(notice);
    }

    if let Some(error) = &app.search_error {
        let retry = !app.search_loading && !app.search_query.trim().is_empty();
        let card = container(
            column![
                row![
                    icon(icons::TRIANGLE_ALERT, 16.0, c(t.danger)),
                    text("Search failed")
                        .size(13.0)
                        .font(ui_weight(mode, iced::font::Weight::Semibold))
                        .color(c(t.danger)),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                text(error.clone())
                    .size(12.0)
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text } else { t.text }))
                    .wrapping(Wrapping::Word),
                if retry {
                    action_button(
                        app,
                        "search-retry",
                        Some(icons::REFRESH_CW),
                        if glass { "Retry" } else { "[ RETRY ]" },
                        mode_variant(glass, false, false),
                        Length::Shrink,
                        true,
                        Some(Message::SearchSubmit),
                    )
                } else {
                    space().height(0).into()
                },
            ]
            .spacing(7)
            .width(Fill),
        )
        .padding(if glass { [11, 12] } else { [9, 10] })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(t.danger.with_alpha(0.10)))),
            border: Border {
                color: c(t.danger.with_alpha(0.42)),
                width: 1.0,
                radius: if glass { 16.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        });
        let card_el: Element<'_, Message> = card.into();
        content = content.push(card_el);
    }

    if let Some(notice) = &app.search_notice {
        let card = container(
            row![
                icon(icons::TRIANGLE_ALERT, 15.0, c(Rgba::rgb(253, 230, 138))),
                text(notice.clone())
                    .size(11.5)
                    .font(ui_regular(mode))
                    .color(c(Rgba::rgb(254, 243, 199)))
                    .wrapping(Wrapping::Word)
                    .width(Fill),
                icon_button(
                    app,
                    "search-dismiss-notice",
                    icons::X,
                    13.0,
                    34.0,
                    ButtonKind::Ghost,
                    true,
                    false,
                    Some(Message::SearchDismissNotice),
                ),
            ]
            .spacing(7)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(if glass { [8, 10] } else { [6, 8] })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(crate::theme::rgba_hex("#451a03", 0.25)))),
            border: Border {
                color: c(crate::theme::hex("#78350f")),
                width: 1.0,
                radius: if glass { 14.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        });
        let card_el: Element<'_, Message> = card.into();
        content = content.push(card_el);
    }

    if app.search_loading {
        for index in 0..3 {
            let row_el = shimmer_row(app, index, content_w);
            content = content.push(row_el);
        }
    } else if let Some(results) = &app.search_results {
        let count = results.len();
        if count > 0 {
            let res_header = row![
                text(if glass { "Results" } else { "[ RESULTS ]" })
                    .size(if glass { 14.0 } else { 12.0 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
                status_badge(
                    app,
                    count_text(count, "track", "tracks"),
                    BadgeTone::Muted,
                ),
                space().width(Fill),
                action_button(
                    app,
                    "search-clear-results",
                    None,
                    if glass { "Clear" } else { "[ CLEAR ]" },
                    mode_variant(glass, false, false),
                    Length::Shrink,
                    true,
                    Some(Message::SearchClearResults),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill);
            let res_header_el: Element<'_, Message> = res_header.into();
            content = content.push(res_header_el);
        }
        let art = 52.0_f32;
        let action_w = 46.0_f32;
        let info_w = (content_w - ROW_PAD_H * 2.0 - art - 12.0 - action_w - 10.0 - 8.0).max(80.0);
        let mono = !glass;
        for item in results.iter().take(60) {
            let job = app.download_jobs.get(&item.id);
            let status = job.map(|job| job.status);
            let is_downloading = app.downloading_id.as_deref() == Some(item.id.as_str())
                || status == Some(DownloadStatus::Downloading);
            let completed = status == Some(DownloadStatus::Completed);
            let failed = status == Some(DownloadStatus::Failed);
            let busy_other = app.download_busy
                && app.downloading_id.as_deref() != Some(item.id.as_str());
            let content_w_text = info_w;
            let title = fit_text(&item.title, content_w_text, if glass { 14.5 } else { 13.5 }, mono);
            let meta = fit_text(
                &format!("{} · {}", item.author, format_time(item.duration as f64)),
                content_w_text,
                11.5,
                mono,
            );
            let mut info = column![
                text(title)
                    .size(if glass { 14.5 } else { 13.5 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text_bright } else { t.text_bright }))
                    .wrapping(Wrapping::None),
                text(meta)
                    .size(if glass { 11.5 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::None),
            ]
            .spacing(2)
            .width(Fill);
            if is_downloading {
                let bar_w = (content_w_text - 4.0).max(60.0);
                info = info.push(container(activity_bar(app, bar_w, 3.0)).padding(iced::Padding {
                    top: 5.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                }));
            }
            let action: Element<'_, Message> = if is_downloading {
                container(activity_dots(app, 17.0))
                    .width(Length::Fixed(44.0))
                    .height(Length::Fixed(44.0))
                    .center_x(Fill)
                    .center_y(Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(if glass {
                            g.accent_soft
                        } else {
                            t.input
                        }))),
                        border: Border {
                            color: c(if glass { g.accent.with_alpha(0.55) } else { t.border_bright }),
                            width: 1.0,
                            radius: if glass { 999.0.into() } else { 0.0.into() },
                        },
                        ..Default::default()
                    })
                    .into()
            } else if completed {
                container(icon(
                    icons::CHECK,
                    19.0,
                    c(if glass { g.accent } else { Rgba::rgb(110, 231, 183) }),
                ))
                .width(Length::Fixed(44.0))
                .height(Length::Fixed(44.0))
                .center_x(Length::Fixed(44.0))
                .center_y(Length::Fixed(44.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.accent_soft
                    } else {
                        t.tag_bg
                    }))),
                    border: Border {
                        color: c(if glass { g.accent.with_alpha(0.35) } else { t.border_bright }),
                        width: 1.0,
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                })
                .into()
            } else if failed {
                icon_button(
                    app,
                    &format!("search-dl-{}", item.id),
                    icons::TRIANGLE_ALERT,
                    18.0,
                    44.0,
                    ButtonKind::Danger,
                    !app.download_busy,
                    false,
                    if app.download_busy {
                        None
                    } else {
                        Some(Message::DownloadSingle(item.id.clone()))
                    },
                )
            } else {
                icon_button(
                    app,
                    &format!("search-dl-{}", item.id),
                    icons::DOWNLOAD,
                    19.0,
                    44.0,
                    mode_variant(glass, false, true),
                    !busy_other && app.downloading_id.is_none(),
                    false,
                    if busy_other || app.downloading_id.is_some() {
                        None
                    } else {
                        Some(Message::DownloadSingle(item.id.clone()))
                    },
                )
            };
            let row_id = format!("search-result-{}", item.id);
            let search_is_current = app.mobile_search_result_is_active(item);
            let body = container(
                row![
                    art_tile(app, Some(&item.id), art, 12.0),
                    info,
                    action,
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .padding(iced::Padding {
                top: 8.0,
                right: ROW_PAD_H,
                bottom: 8.0,
                left: ROW_PAD_H,
            })
            .width(Fill);
            let style = row_style_for(app, &row_id, search_is_current || is_downloading);
            let row_el: Element<'_, Message> = container(body)
                .width(Fill)
                .style(move |_: &Theme| style)
                .into();
            let row_el = long_press_wrap(
                row_el,
                app,
                row_id,
                Message::MobileOpenTrackMenu {
                    track_id: item.id.clone(),
                    source: ContextSource::Search,
                    playlist_id: None,
                    queue_entry_id: None,
                },
            );
            content = content.push(row_el);
        }
        if results.is_empty() {
            content = content.push(empty_state(
                app,
                icons::SEARCH,
                if glass { "No results yet" } else { "[ NO RESULTS ]" },
                if glass {
                    "Try a different search query."
                } else {
                    "> try a different query"
                },
            ));
        }
    } else {
        content = content.push(empty_state(
            app,
            icons::SEARCH,
            if glass { "Find something to play" } else { "[ AWAITING QUERY ]" },
            if glass {
                "Search YouTube Music, or enter a query in external mode to download with yt-dlp."
            } else {
                "> enter query to search youtube music or external yt-dlp sources"
            },
        ));
    }

    let scroll_content = column![content, space().height(10)]
        .width(Fill)
        .padding(iced::Padding {
            top: 6.0,
            right: H_PAD,
            bottom: 10.0,
            left: H_PAD,
        });
    mscroll(scroll_content, t, mode)
        .height(Fill)
        .width(Fill)
        .into()
}

fn shimmer_row<'a>(app: &'a App, index: usize, content_w: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let base = if glass { t.glass.row } else { t.panel };
    let bright = if glass { t.glass.row_hover } else { t.hover };
    let phase = app.mobile_anim_time;
    let shimmer = (0.35 + 0.35 * ((phase * 3.2 + index as f32 * 0.9).sin() * 0.5 + 0.5)).clamp(0.0, 1.0);
    let block_color = base.mix(bright, shimmer);
    let art_size = 52.0;
    let line_w = (content_w - ROW_PAD_H * 2.0 - art_size - 12.0 - 46.0 - 10.0).max(90.0);
    let block = |w: f32, h: f32| -> Element<'a, Message> {
        container(space())
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(block_color))),
                border: Border {
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    };
    let body = container(
        row![
            container(space())
                .width(Length::Fixed(art_size))
                .height(Length::Fixed(art_size))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(block_color))),
                    border: Border {
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            column![block(line_w * 0.72, 12.0), block(line_w * 0.45, 10.0)]
                .spacing(8)
                .width(Fill),
            block(42.0, 42.0),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(iced::Padding {
        top: 8.0,
        right: ROW_PAD_H,
        bottom: 8.0,
        left: ROW_PAD_H,
    })
    .width(Fill);
    let t2 = t;
    let m2 = mode;
    container(body)
        .width(Fill)
        .style(move |_| {
            let mut s = row_card_style(t2, m2, false);
            if m2 == UiMode::Glass {
                s.border.radius = 18.0.into();
            } else {
                s.border.radius = 0.0.into();
            }
            s
        })
        .into()
}

fn empty_state<'a>(
    app: &'a App,
    svg: &'static [u8],
    title: &str,
    subtitle: &str,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    panel_surface(
        app,
        column![
            container(icon(svg, 26.0, c(if glass { g.accent } else { t.text_muted })))
                .padding(12)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.accent_soft
                    } else {
                        t.input
                    }))),
                    border: Border {
                        color: c(if glass { g.border_strong } else { t.border }),
                        width: 1.0,
                        radius: if glass { 18.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                }),
            text(title.to_string())
                .size(if glass { 16.0 } else { 13.0 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright }))
                .align_x(Alignment::Center),
            text(subtitle.to_string())
                .size(if glass { 12.5 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .align_x(Alignment::Center)
                .wrapping(Wrapping::Word),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .width(Fill)
        .into(),
        iced::Padding {
            top: 22.0,
            right: 18.0,
            bottom: 22.0,
            left: 18.0,
        },
        if glass { 22.0 } else { 0.0 },
        true,
    )
}

// ---------------------------------------------------------------------------
// Playlists
// ---------------------------------------------------------------------------

fn playlists_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let content_w = screen_w - H_PAD * 2.0;
    let subtitle = if glass {
        format!(
            "{} · local collections",
            count_text(app.playlists.len(), "playlist", "playlists")
        )
    } else {
        format!("{} stored", count_text(app.playlists.len(), "playlist", "playlists"))
    };
    let title = if glass { "Playlists" } else { "Playlist Vault" };
    let actions = row![
        action_button(
            app,
            "playlists-create-open",
            Some(icons::PLUS),
            if glass { "New" } else { "[ NEW ]" },
            mode_variant(glass, false, true),
            Length::Shrink,
            true,
            Some(Message::MobileDialogOpenCreatePlaylist),
        ),
        action_button(
            app,
            "playlists-import",
            Some(icons::UPLOAD),
            if app.csv_import_busy {
                if glass { "Importing…" } else { "[ IMPORTING… ]" }
            } else if glass {
                "Import CSV"
            } else {
                "[ IMPORT CSV ]"
            },
            mode_variant(glass, false, false),
            Length::Shrink,
            !app.csv_import_busy,
            if app.csv_import_busy {
                None
            } else {
                Some(Message::MobilePlaylistImport)
            },
        ),
        action_button(
            app,
            "playlists-export",
            Some(icons::DOWNLOAD),
            if glass { "Export CSV" } else { "[ EXPORT CSV ]" },
            mode_variant(glass, false, false),
            Length::Shrink,
            !app.playlists.is_empty(),
            if app.playlists.is_empty() {
                None
            } else {
                Some(Message::MobilePlaylistExport)
            },
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill)
    .wrap();
    let header = header_card(app, title, subtitle, Some(actions.into()));
    let mut content = column![header].spacing(10).width(Fill);

    if let Some(notice) = &app.playlist_notice {
        let notice_el: Element<'_, Message> = container(
            row![
                icon(
                    icons::SPARKLES,
                    15.0,
                    c(if glass { g.accent } else { t.border_bright })
                ),
                text(notice.clone())
                    .size(if glass { 11.5 } else { 10.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_bright } else { t.text_bright }))
                    .wrapping(Wrapping::Word)
                    .width(Fill),
                icon_button(
                    app,
                    "playlists-dismiss-notice",
                    icons::X,
                    13.0,
                    30.0,
                    mode_variant(glass, false, false),
                    true,
                    false,
                    Some(Message::DismissPlaylistNotice),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(if glass { [8, 10] } else { [6, 8] })
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass {
                g.accent_soft.with_alpha(0.55)
            } else {
                t.input
            }))),
            border: Border {
                color: c(if glass { g.accent.with_alpha(0.35) } else { t.border_bright }),
                width: 1.0,
                radius: if glass { 14.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        })
        .into();
        content = content.push(notice_el);
    }

    let mut list = column![].spacing(9).width(Fill);
    if app.playlists.is_empty() {
        list = list.push(empty_state(
            app,
            icons::LIST_MUSIC,
            if glass { "No playlists yet" } else { "[ NO PLAYLISTS ]" },
            if glass {
                "Create a playlist or import an Exportify CSV to get started."
            } else {
                "> create a playlist or import exportify csv"
            },
        ));
    }
    let mono = !glass;
    for playlist in &app.playlists {
        let selected = app.selected_playlist.as_deref() == Some(playlist.id.as_str());
        let count = playlist.track_ids.len();
        let expand_key = format!("playlist-expand-{}", playlist.id);
        let expand_t = if app.anim_targets.contains_key(&expand_key)
            || app.anim_values.contains_key(&expand_key)
        {
            app.anim_value(&expand_key).clamp(0.0, 1.0)
        } else if selected {
            1.0
        } else {
            0.0
        };
        let expanded = selected || expand_t > 0.004;
        let eased_expand = crate::state::ease_out_cubic(expand_t);
        let name = fit_text(&playlist.name, content_w - 190.0, 15.0, mono);
        let header_row = row![
            container(icon(icons::LIST_MUSIC, 21.0, c(if glass { g.accent } else { t.border_bright })))
                .width(42.0)
                .height(42.0)
                .center_x(Length::Fixed(42.0))
                .center_y(Length::Fixed(42.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.accent_soft
                    } else {
                        t.input
                    }))),
                    border: Border {
                        color: c(if glass { g.border_strong } else { t.border }),
                        width: 1.0,
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                }),
            column![
                text(name)
                    .size(if glass { 15.0 } else { 14.0 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text_bright } else { t.text_bright }))
                    .wrapping(Wrapping::None),
                text(count_text(count, "track", "tracks"))
                    .size(if glass { 12.0 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(2)
            .width(Fill),
            icon_button(
                app,
                &format!("playlist-play-{}", playlist.id),
                icons::PLAY_FILLED,
                18.0,
                40.0,
                mode_variant(glass, false, true),
                count > 0,
                false,
                if count > 0 {
                    Some(Message::PlayPlaylist(playlist.id.clone()))
                } else {
                    None
                },
            ),
            chevron_button(
                app,
                &format!("playlist-toggle-{}", playlist.id),
                40.0,
                mode_variant(glass, selected, false),
                true,
                selected,
                eased_expand * std::f32::consts::PI,
                Some(Message::SelectPlaylist(if selected {
                    None
                } else {
                    Some(playlist.id.clone())
                })),
            ),
        ]
        .spacing(9)
        .align_y(Alignment::Center)
        .width(Fill);

        let mut card = column![header_row].spacing(8).width(Fill);
        if expanded {
            let mut expanded_col = column![].spacing(8).width(Fill);
            let playlist_actions = row![
                action_button(
                    app,
                    &format!("playlist-action-play-{}", playlist.id),
                    Some(icons::PLAY_FILLED),
                    if glass { "Play" } else { "[ PLAY ]" },
                    mode_variant(glass, false, true),
                    Length::Shrink,
                    count > 0,
                    if count > 0 {
                        Some(Message::PlayPlaylist(playlist.id.clone()))
                    } else {
                        None
                    },
                ),
                action_button(
                    app,
                    &format!("playlist-action-shuffle-{}", playlist.id),
                    Some(icons::SHUFFLE),
                    if glass { "Shuffle" } else { "[ SHUFFLE ]" },
                    mode_variant(glass, false, false),
                    Length::Shrink,
                    count > 0,
                    if count > 0 {
                        Some(Message::MobilePlaylistPlayShuffle(playlist.id.clone()))
                    } else {
                        None
                    },
                ),
                action_button(
                    app,
                    &format!("playlist-action-queue-{}", playlist.id),
                    Some(icons::LIST_MUSIC),
                    if glass { "Queue" } else { "[ QUEUE ]" },
                    mode_variant(glass, false, false),
                    Length::Shrink,
                    count > 0,
                    if count > 0 {
                        Some(Message::MobilePlaylistAddToQueue(playlist.id.clone()))
                    } else {
                        None
                    },
                ),
                action_button(
                    app,
                    &format!("playlist-action-rename-{}", playlist.id),
                    None,
                    if glass { "Rename" } else { "[ RENAME ]" },
                    mode_variant(glass, false, false),
                    Length::Shrink,
                    true,
                    Some(Message::MobileDialogOpenRenamePlaylist(playlist.id.clone())),
                ),
                action_button(
                    app,
                    &format!("playlist-action-delete-{}", playlist.id),
                    Some(icons::TRASH),
                    if glass { "Delete" } else { "[ DELETE ]" },
                    ButtonKind::Danger,
                    Length::Shrink,
                    true,
                    Some(Message::MobileDialogOpenDeletePlaylist(playlist.id.clone())),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill)
            .wrap();
            expanded_col = expanded_col.push(playlist_actions);

            if playlist.track_ids.is_empty() {
                expanded_col = expanded_col.push(
                    text(if glass {
                        "This playlist is empty. Long-press a track in Library to add it."
                    } else {
                        "> empty playlist — long-press a track in library"
                    })
                    .size(if glass { 12.0 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::Word),
                );
            }
            let track_text_w = (content_w - 232.0).max(80.0);
            for (index, track_id) in playlist.track_ids.iter().take(120).enumerate() {
                let Some(track) = app.tracks.iter().find(|track| &track.id == track_id) else {
                    continue;
                };
                let entry_id = playlist
                    .entry_ids
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| track_id.clone());
                let is_current = app.mobile_track_is_active(track);
                let is_playing = app.mobile_track_is_playing(track);
                let title = fit_text(&display_title(track), track_text_w, 13.5, mono);
                let author = fit_text(&track.author, track_text_w, 11.0, mono);
                let message = if entry_id.is_empty() {
                    Message::PlayTrack(track.id.clone())
                } else {
                    Message::PlayPlaylistEntry {
                        playlist_id: playlist.id.clone(),
                        entry_id: entry_id.clone(),
                    }
                };
                let row_id = format!("playlist-entry-{}-{}", playlist.id, entry_id);
                let main_inner = row![
                    art_tile(app, Some(&track.id), 38.0, 10.0),
                    column![
                        text(title)
                            .size(if glass { 13.5 } else { 12.5 })
                            .font(ui_weight(mode, iced::font::Weight::Semibold))
                            .color(c(if is_current && glass {
                                g.accent
                            } else if glass {
                                g.text_bright
                            } else {
                                t.text_bright
                            }))
                            .wrapping(Wrapping::None),
                        text(author)
                            .size(if glass { 11.0 } else { 10.5 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_muted }))
                            .wrapping(Wrapping::None),
                    ]
                    .spacing(1)
                    .width(Fill),
                    container(
                        if is_current && is_playing {
                            equalizer_bars(app, 14.0, 2.5, 2.0)
                        } else {
                            text(format_duration(track.duration))
                                .size(10.5)
                                .font(ui_regular(mode))
                                .color(c(if glass { g.text_muted } else { t.text_muted }))
                                .into()
                        }
                    )
                    .width(Length::Fixed(34.0))
                    .align_x(Alignment::End),
                ]
                .spacing(9)
                .align_y(Alignment::Center)
                .width(Fill);
                let main_btn = button(container(main_inner).padding(iced::Padding {
                    top: 5.0,
                    right: 2.0,
                    bottom: 5.0,
                    left: 4.0,
                }))
                .padding(0)
                .width(Fill)
                .on_press(tap(row_id.clone(), message))
                .style(move |_, status| {
                    let pressed = matches!(status, button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if pressed {
                            c(if glass { g.row_hover } else { t.hover })
                        } else {
                            Color::TRANSPARENT
                        })),
                        text_color: c(t.text),
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: true,
                    }
                });
                let up = icon_button(
                    app,
                    &format!("playlist-move-up-{}-{}", playlist.id, entry_id),
                    icons::CHEVRON_UP,
                    13.0,
                    32.0,
                    mode_variant(glass, false, false),
                    index > 0,
                    false,
                    if index == 0 {
                        None
                    } else {
                        Some(Message::MovePlaylistEntry {
                            playlist_id: playlist.id.clone(),
                            from: index,
                            to: index - 1,
                        })
                    },
                );
                let down = icon_button(
                    app,
                    &format!("playlist-move-down-{}-{}", playlist.id, entry_id),
                    icons::CHEVRON_DOWN,
                    13.0,
                    32.0,
                    mode_variant(glass, false, false),
                    index + 1 < playlist.track_ids.len(),
                    false,
                    if index + 1 >= playlist.track_ids.len() {
                        None
                    } else {
                        Some(Message::MovePlaylistEntry {
                            playlist_id: playlist.id.clone(),
                            from: index,
                            to: index + 1,
                        })
                    },
                );
                let remove = icon_button(
                    app,
                    &format!("playlist-remove-{}-{}", playlist.id, entry_id),
                    icons::TRASH,
                    13.0,
                    32.0,
                    ButtonKind::Danger,
                    true,
                    false,
                    Some(Message::RemovePlaylistEntry {
                        playlist_id: playlist.id.clone(),
                        entry_id: entry_id.clone(),
                    }),
                );
                let row_inner = row![
                    container(main_btn).width(Fill),
                    up,
                    down,
                    remove,
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Fill);
                let lp_active = app.mobile_long_press_active.as_deref() == Some(row_id.as_str());
                let lp_armed = lp_active && app.mobile_long_press_armed;
                let row_el = container(row_inner)
                    .width(Fill)
                    .padding(iced::Padding {
                        top: 1.0,
                        right: 2.0,
                        bottom: 1.0,
                        left: 2.0,
                    })
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(if lp_active {
                            if glass {
                                if lp_armed {
                                    g.accent_soft.mix(g.row_hover, 0.35)
                                } else {
                                    g.accent_soft
                                }
                            } else {
                                t.hover
                            }
                        } else if is_current {
                            if glass { g.accent_soft } else { t.hover }
                        } else {
                            Rgba::rgba(0, 0, 0, 0.0)
                        }))),
                        border: Border {
                            color: c(if lp_active {
                                if glass { g.accent } else { t.border_bright }
                            } else if is_current {
                                if glass { g.accent.with_alpha(0.45) } else { t.border_bright }
                            } else {
                                Rgba::rgba(0, 0, 0, 0.0)
                            }),
                            width: if lp_active || is_current { 1.0 } else { 0.0 },
                            radius: if glass { 10.0.into() } else { 0.0.into() },
                        },
                        shadow: if lp_active && glass {
                            Shadow {
                                color: c(g.accent_glow.with_alpha(if lp_armed { 0.8 } else { 0.35 })),
                                offset: Vector::new(0.0, 1.0),
                                blur_radius: if lp_armed { 16.0 } else { 8.0 },
                            }
                        } else {
                            Shadow::default()
                        },
                        snap: true,
                        ..Default::default()
                    });
                let row_el = long_press_wrap(
                    row_el,
                    app,
                    row_id,
                    Message::MobileOpenTrackMenu {
                        track_id: track.id.clone(),
                        source: ContextSource::Playlist,
                        playlist_id: Some(playlist.id.clone()),
                        queue_entry_id: None,
                    },
                );
                expanded_col = expanded_col.push(row_el);
            }
            card = card.push(reveal_height(expanded_col, eased_expand));
        }
        let card: Element<'_, Message> = card.into();
        list = list.push(panel_surface(
            app,
            card,
            iced::Padding {
                top: 10.0,
                right: 12.0,
                bottom: 10.0,
                left: 12.0,
            },
            if glass { 20.0 } else { 0.0 },
            false,
        ));
    }

    let scroll_content = column![content, list, space().height(8)]
        .spacing(10)
        .width(Fill)
        .padding(iced::Padding {
            top: 6.0,
            right: H_PAD,
            bottom: 10.0,
            left: H_PAD,
        });
    mscroll(scroll_content, t, mode)
        .height(Fill)
        .width(Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn meta_row<'a>(app: &'a App, label: &str, value: String) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    row![
        text(label.to_string())
            .size(if glass { 11.5 } else { 10.5 })
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted })),
        space().width(Fill),
        text(value)
            .size(if glass { 12.0 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text } else { t.text_bright }))
            .wrapping(Wrapping::None),
    ]
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}

fn mobile_plugin_icon(entry: &str) -> &'static [u8] {
    match entry {
        "builtin:yt-dlp" => icons::DOWNLOAD,
        "builtin:discord" => icons::GLOBE,
        "builtin:lyrics-overlay" => icons::MIC,
        "builtin:equalizer" => icons::AUDIO_LINES,
        _ => icons::STORE,
    }
}

fn mobile_marketplace_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let _content_w = screen_w - H_PAD * 2.0;

    let android_plugins = plugins::for_platform(PluginPlatform::Android);
    let enabled_count = android_plugins
        .iter()
        .filter(|plugin| app.manifest_plugin_enabled(plugin))
        .count();
    let subtitle = if glass {
        format!(
            "Themes, verified plugins and yt-dlp runtime dependencies · {enabled_count} of {} enabled",
            android_plugins.len()
        )
    } else {
        format!(
            "themes / plugins / yt-dlp deps · {enabled_count} of {} enabled",
            android_plugins.len()
        )
    };
    let version_extra: Element<'_, Message> = row![
        space().width(Fill),
        status_badge(app, format!("v{APP_VERSION}"), BadgeTone::Muted),
    ]
    .width(Fill)
    .into();
    let header = header_card(app, "Marketplace", subtitle, Some(version_extra));

    let tab_row = row![
        container(action_button(
            app,
            "mobile-marketplace-tab-plugins",
            None,
            if glass { "Plugins" } else { "[ PLUGINS ]" },
            mode_variant(glass, app.marketplace_tab == crate::state::MarketplaceTab::Plugins, false),
            Fill,
            true,
            Some(Message::MarketplaceTabChanged(crate::state::MarketplaceTab::Plugins)),
        ))
        .width(FillPortion(1)),
        container(action_button(
            app,
            "mobile-marketplace-tab-themes",
            None,
            if glass { "Themes" } else { "[ THEMES ]" },
            mode_variant(glass, app.marketplace_tab == crate::state::MarketplaceTab::Themes, false),
            Fill,
            true,
            Some(Message::MarketplaceTabChanged(crate::state::MarketplaceTab::Themes)),
        ))
        .width(FillPortion(1)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut content = column![header, tab_row].spacing(10).width(Fill);
    if app.marketplace_tab == crate::state::MarketplaceTab::Plugins {
        for plugin in &android_plugins {
            let enabled = app.manifest_plugin_enabled(plugin);
            let accent = if glass { g.accent } else { t.border_bright };
            let platform_label = plugin
                .platforms
                .iter()
                .map(|platform| platform.label())
                .collect::<Vec<_>>()
                .join(" + ");
            let header_row = row![
                container(icon(
                    mobile_plugin_icon(&plugin.entry),
                    19.0,
                    c(accent),
                ))
                .width(40.0)
                .height(40.0)
                .center_x(Length::Fixed(40.0))
                .center_y(Length::Fixed(40.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.accent_soft
                    } else {
                        t.input
                    }))),
                    border: Border {
                        color: c(if glass { g.border_strong } else { t.border }),
                        width: 1.0,
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                }),
                column![
                    row![
                        text(plugin.name.clone())
                            .size(if glass { 14.5 } else { 13.0 })
                            .font(ui_weight(mode, iced::font::Weight::Semibold))
                            .color(c(if glass { g.text_bright } else { t.text_bright }))
                            .wrapping(Wrapping::None),
                        text(format!("v{}", plugin.version))
                            .size(if glass { 10.0 } else { 9.5 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_muted }))
                            .wrapping(Wrapping::None),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Fill),
                    text(format!("{} · {}", plugin.author, platform_label))
                        .size(if glass { 10.5 } else { 9.5 })
                        .font(ui_regular(mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted }))
                        .wrapping(Wrapping::None),
                ]
                .spacing(2)
                .width(Fill),
                anim_toggle_switch(
                    app,
                    &format!("marketplace-toggle-{}", plugin.id),
                    enabled,
                    Message::ToggleManifestPlugin(plugin.id.clone()),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill);

            let mut card_col = column![
                header_row,
                text(plugin.description.clone())
                    .size(if glass { 12.0 } else { 11.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::Word),
                text(plugin.capabilities.join(" · "))
                    .size(if glass { 10.0 } else { 9.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_dim } else { t.text_dim }))
                    .wrapping(Wrapping::Word),
            ]
            .spacing(7)
            .width(Fill);

            if plugin.entry == "builtin:yt-dlp" {
                card_col = card_col.push(mobile_ytdlp_dependency_card(app));
            } else if plugin.plugin_type == PluginType::Declarative {
                if !plugin.settings.is_empty() {
                    let labels = plugin
                        .settings
                        .iter()
                        .map(|setting| setting.label.clone())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    card_col = card_col.push(
                        text(format!("Declared settings: {labels}"))
                            .size(if glass { 11.0 } else { 10.0 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_muted }))
                            .wrapping(Wrapping::Word),
                    );
                }
                card_col = card_col.push(
                    text(if glass {
                        "Manifest-only community plugin. Enable state is saved locally; native behaviour requires an audited built-in entry."
                    } else {
                        "> manifest-only plugin · enable state saved locally"
                    })
                    .size(if glass { 10.5 } else { 9.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_dim } else { t.text_dim }))
                    .wrapping(Wrapping::Word),
                );
            }
            content = content.push(panel_surface(
                app,
                card_col.into(),
                iced::Padding {
                    top: 12.0,
                    right: 12.0,
                    bottom: 12.0,
                    left: 12.0,
                },
                if glass { 22.0 } else { 0.0 },
                false,
            ));
        }

        content = content.push(panel_surface(
            app,
            column![
                section_heading(app, "Community Plugins", "reviewed manifests"),
                text(if glass {
                    "Submit plugins on Discord for manual review. Approved manifests live in plugins/<id>/plugin.json and appear on desktop and Android after a rebuild; desktop-only plugins are hidden here."
                } else {
                    "> submit on discord · reviewed plugins/<id>/plugin.json · desktop-only hidden"
                })
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
                action_button(
                    app,
                    "mobile-marketplace-submit-discord",
                    Some(icons::EXTERNAL_LINK),
                    if glass { "Submit on Discord" } else { "[ SUBMIT ON DISCORD ]" },
                    mode_variant(glass, false, false),
                    Fill,
                    true,
                    Some(Message::OpenExternal("https://discord.gg/GTDb58kMGK".to_string())),
                ),
            ]
            .spacing(8)
            .width(Fill)
            .into(),
            iced::Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
            if glass { 22.0 } else { 0.0 },
            false,
        ));
    } else {
        content = content.push(mobile_theme_gallery(app));
        content = content.push(panel_surface(
            app,
            column![
                section_heading(app, "Themes & Custom CSS", "native tokens"),
                text(if glass {
                    "Theme presets switch the full native token palette live. Legacy WebView custom CSS is preserved in the preferences schema but is not executed by the native renderer."
                } else {
                    "> native theme tokens · legacy webview css preserved, not executed"
                })
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
            ]
            .spacing(7)
            .width(Fill)
            .into(),
            iced::Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
            if glass { 22.0 } else { 0.0 },
            false,
        ));
    }

    mscroll(content, t, mode)
        .id(iced::widget::Id::new("aurora-mobile-marketplace-scroll"))
        .height(Fill)
        .width(Fill)
        .into()
}

fn mobile_whatsnew_layer(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let insets = app.safe_insets;
    let total_h = app.window_size.height.max(640.0);
    let open_t = if app.settings.animations_enabled {
        crate::state::ease_out_cubic(anim(app, "mobile:whatsnew").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let state = &app.changelog;
    let pending = state.pending_version.clone();
    let result = state.result.as_ref();
    let range_label = result
        .map(|r| r.range_label.clone())
        .unwrap_or_else(|| match &pending {
            Some(prev) => format!(
                "v{} → v{APP_VERSION}",
                prev.trim_start_matches('v')
            ),
            None => format!("v{PREVIOUS_APP_VERSION} → v{APP_VERSION}"),
        });
    let compare_url = result
        .map(|r| {
            if r.ok {
                r.url.clone()
            } else if !r.compare_url.is_empty() {
                r.compare_url.clone()
            } else {
                format!(
                    "{GITHUB_URL}/compare/v{PREVIOUS_APP_VERSION}...v{APP_VERSION}"
                )
            }
        })
        .unwrap_or_else(|| {
            format!("{GITHUB_URL}/compare/v{PREVIOUS_APP_VERSION}...v{APP_VERSION}")
        });
    let bright = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let accent = if glass { g.accent } else { t.border_bright };

    let close_btn = icon_button(
        app,
        "mobile-whatsnew-close",
        icons::X,
        17.0,
        40.0,
        mode_variant(glass, false, false),
        true,
        false,
        Some(Message::DismissChangelog),
    );
    let header_row = row![
        container(icon(icons::SPARKLES, 18.0, c(accent)))
            .width(38.0)
            .height(38.0)
            .center_x(Length::Fixed(38.0))
            .center_y(Length::Fixed(38.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(if glass {
                    g.accent_soft
                } else {
                    t.input
                }))),
                border: Border {
                    color: c(if glass { g.border_strong } else { t.border }),
                    width: 1.0,
                    radius: if glass { 12.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            }),
        column![
            text(if glass {
                format!("What's New in v{APP_VERSION}")
            } else {
                format!("> WHAT'S NEW // v{APP_VERSION}")
            })
            .size(if glass { 18.0 } else { 14.5 })
            .font(ui_weight(mode, iced::font::Weight::Bold))
            .color(c(bright))
            .wrapping(Wrapping::None),
            text(range_label)
                .size(if glass { 11.0 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(muted))
                .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Fill),
        close_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut body = column![].spacing(8).width(Fill);
    if state.loading {
        body = body.push(
            row![
                activity_dots(app, 18.0),
                text(if glass {
                    "Loading release notes…"
                } else {
                    "> loading release notes..."
                })
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(muted)),
            ]
            .spacing(9)
            .align_y(Alignment::Center)
            .width(Fill),
        );
    } else if let Some(result) = result {
        if result.ok && !result.bullets.is_empty() {
            for bullet in &result.bullets {
                body = body.push(
                    row![
                        container(space())
                            .width(6.0)
                            .height(6.0)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c(accent))),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        text(bullet.clone())
                            .size(if glass { 12.0 } else { 11.0 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text } else { t.text }))
                            .wrapping(Wrapping::Word)
                            .width(Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Start)
                    .width(Fill),
                );
            }
        } else if result.ok {
            body = body.push(
                text(if glass {
                    "No notable changes were listed for this range."
                } else {
                    "> no notable changes listed"
                })
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(muted))
                .wrapping(Wrapping::Word),
            );
        } else {
            body = body.push(
                text(if glass {
                    "Release notes are unavailable right now. You can still open the compare link on GitHub."
                } else {
                    "> release notes unavailable · compare on github"
                })
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(muted))
                .wrapping(Wrapping::Word),
            );
        }
    } else {
        body = body.push(
            text(if glass {
                "Release notes are unavailable right now."
            } else {
                "> release notes unavailable"
            })
            .size(if glass { 12.0 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(muted))
            .wrapping(Wrapping::Word),
        );
    }

    let body_h = (total_h * 0.38).clamp(180.0, 420.0);
    let notes_scroll: Element<'_, Message> = mscroll(body, t, mode)
        .id(iced::widget::Id::new("aurora-mobile-whatsnew-scroll"))
        .height(Length::Fixed(body_h))
        .width(Fill)
        .into();
    let link_line = text(compare_url.clone())
        .size(if glass { 10.0 } else { 9.5 })
        .font(ui_regular(mode))
        .color(c(accent))
        .wrapping(Wrapping::Word);
    let action_row = row![
        container(action_button(
            app,
            "mobile-whatsnew-compare",
            Some(icons::EXTERNAL_LINK),
            if glass { "Compare on GitHub" } else { "[ COMPARE ]" },
            mode_variant(glass, false, false),
            Fill,
            true,
            Some(Message::OpenExternal(compare_url.clone())),
        ))
        .width(FillPortion(1)),
        container(action_button(
            app,
            "mobile-whatsnew-dismiss",
            Some(icons::CHECK),
            if glass { "Dismiss" } else { "[ DISMISS ]" },
            mode_variant(glass, false, true),
            Fill,
            true,
            Some(Message::DismissChangelog),
        ))
        .width(FillPortion(1)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    let panel = panel_surface(
        app,
        column![header_row, notes_scroll, link_line, action_row]
            .spacing(9)
            .width(Fill)
            .into(),
        iced::Padding {
            top: 14.0,
            right: 14.0,
            bottom: 14.0,
            left: 14.0,
        },
        if glass { 26.0 } else { 0.0 },
        true,
    );
    let offset = (1.0 - open_t) * 26.0;
    let backdrop = button(space())
        .width(Fill)
        .height(Fill)
        .on_press(Message::DismissChangelog)
        .padding(0)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(Color::from_rgba(
                0.0,
                0.0,
                0.0,
                (open_t * 0.58).clamp(0.0, 0.58),
            ))),
            text_color: Color::TRANSPARENT,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });
    let layer = stack(vec![
        backdrop.into(),
        container(panel)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .padding(iced::Padding {
                top: insets.top + 14.0 + offset,
                right: insets.right + 14.0,
                bottom: insets.bottom + 14.0 - offset * 0.5,
                left: insets.left + 14.0,
            })
            .into(),
    ])
    .width(Fill)
    .height(Fill);
    event_barrier(layer)
}

fn mobile_ytdlp_dependency_card<'a>(app: &'a App) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let content_w = (screen_w - H_PAD * 2.0).max(280.0);
    let deps = &app.deps_status;
    let busy = app.deps_busy;

    // ---- Install dependencies (compact) ----
    let (badge_label, badge_tone, status_color) = match deps.phase {
        DepPhase::NotInstalled => ("Not installed", BadgeTone::Muted, if glass { g.text_muted } else { t.text_muted }),
        DepPhase::Downloading => ("Downloading", BadgeTone::Good, if glass { g.accent } else { t.border_bright }),
        DepPhase::Verifying => ("Verifying", BadgeTone::Good, if glass { g.accent } else { t.border_bright }),
        DepPhase::Installed => ("Installed", BadgeTone::Good, if glass { g.accent } else { Rgba::rgb(110, 231, 183) }),
        DepPhase::UpdateAvailable => ("Update available", BadgeTone::Warn, Rgba::rgb(245, 158, 11)),
        DepPhase::Removing => ("Removing", BadgeTone::Muted, if glass { g.text_muted } else { t.text_muted }),
        DepPhase::Error => ("Error", BadgeTone::Bad, t.danger),
    };

    let icon_tile = container(icon(
        icons::PACKAGE,
        21.0,
        c(if glass { g.accent } else { t.border_bright }),
    ))
    .width(40.0)
    .height(40.0)
    .center_x(Length::Fixed(40.0))
    .center_y(Length::Fixed(40.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass {
            g.accent_soft
        } else {
            t.input
        }))),
        border: Border {
            color: c(if glass { g.border_strong } else { t.border }),
            width: 1.0,
            radius: if glass { 12.0.into() } else { 0.0.into() },
        },
        ..Default::default()
    });

    let mut dep_col = column![
        row![
            icon_tile,
            column![
                text(if glass { "Install dependencies" } else { "> INSTALL DEPENDENCIES" })
                    .size(if glass { 17.0 } else { 14.0 })
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
                text("yt-dlp · pure Python runtime dependency")
                    .size(if glass { 11.5 } else { 10.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(2)
            .width(Fill),
            status_badge(app, badge_label.to_string(), badge_tone),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill),
    ]
    .spacing(9)
    .width(Fill);

    if deps.phase == DepPhase::Downloading {
        let progress_w = (content_w - 56.0).max(120.0);
        let ratio = match deps.total_bytes {
            Some(total) if total > 0 => (deps.received_bytes as f32 / total as f32).clamp(0.0, 1.0),
            _ => 0.0,
        };
        if deps.total_bytes.unwrap_or(0) > 0 {
            let fill_w = (progress_w * ratio).max(2.0);
            let bar: Element<'_, Message> = container(
                row![
                    container(space())
                        .width(Length::Fixed(fill_w))
                        .height(Length::Fixed(5.0))
                        .style(move |_: &Theme| container::Style {
                            background: Some(Background::Color(c(if glass {
                                g.accent
                            } else {
                                t.border_bright
                            }))),
                            border: Border {
                                radius: if glass { 999.0.into() } else { 0.0.into() },
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    space().width(Fill),
                ]
                .width(Fill)
                .height(Length::Fixed(5.0)),
            )
            .width(Length::Fixed(progress_w))
            .height(Length::Fixed(5.0))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(if glass {
                    g.input
                } else {
                    t.input
                }))),
                border: Border {
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                    ..Default::default()
                },
                ..Default::default()
            })
            .into();
            dep_col = dep_col.push(bar);
        } else {
            dep_col = dep_col.push(activity_bar(app, progress_w, 5.0));
        }
        dep_col = dep_col.push(meta_row(
            app,
            "Progress",
            format!(
                "{:.1} / {} MB",
                deps.received_bytes as f64 / 1_048_576.0,
                deps.total_bytes
                    .map(|v| format!("{:.1}", v as f64 / 1_048_576.0))
                    .unwrap_or_else(|| "?".to_string())
            ),
        ));
    }
    if deps.phase == DepPhase::Verifying || deps.phase == DepPhase::Removing {
        let progress_w = (content_w - 56.0).max(120.0);
        dep_col = dep_col.push(activity_bar(app, progress_w, 5.0));
    }

    let mut meta: Vec<Element<'_, Message>> = Vec::new();
    if let Some(version) = &deps.version {
        meta.push(meta_row(app, "Version", version.clone()));
    }
    if let Some(latest) = &deps.latest_version {
        meta.push(meta_row(app, "Latest release", latest.clone()));
    }
    if deps.size_bytes > 0 {
        meta.push(meta_row(
            app,
            "Installed size",
            format!("{:.2} MB", deps.size_bytes as f64 / 1_048_576.0),
        ));
    }
    if let Some(checksum) = &deps.checksum {
        let short: String = checksum.chars().take(16).collect();
        meta.push(meta_row(app, "SHA-256", format!("{short}...")));
    }
    if !meta.is_empty() {
        dep_col = dep_col.push(
            container(column(meta).spacing(5).width(Fill))
                .padding(iced::Padding {
                    top: 8.0,
                    right: 10.0,
                    bottom: 8.0,
                    left: 10.0,
                })
                .width(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.input.with_alpha(0.62)
                    } else {
                        t.input
                    }))),
                    border: Border {
                        color: c(if glass { g.border } else { t.border }),
                        width: 1.0,
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                }),
        );
    }

    if let Some(error) = &deps.error {
        let error_text = if error.chars().count() > 240 {
            format!("{}...", error.chars().take(240).collect::<String>())
        } else {
            error.clone()
        };
        dep_col = dep_col.push(
            container(
                text(error_text)
                    .size(if glass { 11.5 } else { 10.5 })
                    .font(ui_regular(mode))
                    .color(c(t.danger))
                    .wrapping(Wrapping::Word),
            )
            .padding(if glass { [8, 10] } else { [6, 8] })
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.danger.with_alpha(0.10)))),
                border: Border {
                    color: c(t.danger.with_alpha(0.38)),
                    width: 1.0,
                    radius: if glass { 12.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            }),
        );
    }

    let install_label = match deps.phase {
        DepPhase::Installed => {
            if glass {
                "Check for updates"
            } else {
                "[ CHECK UPDATES ]"
            }
        }
        DepPhase::UpdateAvailable => {
            if glass {
                "Update yt-dlp"
            } else {
                "[ UPDATE YT-DLP ]"
            }
        }
        DepPhase::Downloading => {
            if glass {
                "Downloading..."
            } else {
                "[ DOWNLOADING... ]"
            }
        }
        DepPhase::Verifying => {
            if glass {
                "Verifying..."
            } else {
                "[ VERIFYING... ]"
            }
        }
        DepPhase::Removing => {
            if glass {
                "Removing..."
            } else {
                "[ REMOVING... ]"
            }
        }
        _ => {
            if glass {
                "Install yt-dlp"
            } else {
                "[ INSTALL YT-DLP ]"
            }
        }
    };
    let install_msg = if busy {
        None
    } else {
        match deps.phase {
            DepPhase::Installed => Some(Message::MobileDepsRefresh),
            _ => Some(Message::MobileDepsInstall),
        }
    };
    let remove_msg = if busy || !deps.installed {
        None
    } else {
        Some(Message::MobileDepsRemove)
    };
    let action_row = row![
        container(action_button(
            app,
            "deps-install",
            if busy { None } else { Some(icons::DOWNLOAD) },
            install_label,
            mode_variant(glass, false, true),
            Fill,
            !busy,
            install_msg,
        ))
        .width(FillPortion(2)),
        container(action_button(
            app,
            "deps-remove",
            Some(icons::TRASH),
            if glass { "Remove" } else { "[ REMOVE ]" },
            ButtonKind::Danger,
            Fill,
            !busy && deps.installed,
            remove_msg,
        ))
        .width(FillPortion(1)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);
    dep_col = dep_col.push(container(action_row).padding(iced::Padding {
        top: 3.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    }));

    let notes_t = anim(app, "mobile:notes");
    let notes_open = app.mobile_notes_open || notes_t > 0.02;
    let chevron = if app.mobile_notes_open {
        icons::CHEVRON_UP
    } else {
        icons::CHEVRON_DOWN
    };
    let notes_toggle = action_button(
        app,
        "deps-notes-toggle",
        Some(chevron),
        if glass {
            "Runtime notes & FFmpeg helper"
        } else {
            "[ RUNTIME NOTES / FFMPEG ]"
        },
        mode_variant(glass, false, false),
        Fill,
        true,
        Some(Message::MobileToggleNotes),
    );
    dep_col = dep_col.push(notes_toggle);
    if notes_open {
        let notes = column![
            text(format!("• {}", JS_RUNTIME_NOTE))
                .size(if glass { 11.0 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
            text(format!("• {}", FFMPEG_NOTE))
                .size(if glass { 11.0 } else { 10.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
            action_button(
                app,
                "deps-companion",
                Some(icons::PACKAGE),
                if glass {
                    "Install optional FFmpeg helper APK"
                } else {
                    "[ INSTALL FFMPEG HELPER APK ]"
                },
                mode_variant(glass, false, false),
                Fill,
                true,
                Some(Message::MobileInstallCompanionHelper),
            ),
        ]
        .spacing(6)
        .width(Fill);
        dep_col = dep_col.push(
            container(notes)
                .padding(iced::Padding {
                    top: 2.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .width(Fill),
        );
    }

    let deps_card = panel_surface(
        app,
        dep_col.into(),
        iced::Padding {
            top: 13.0,
            right: 13.0,
            bottom: 12.0,
            left: 13.0,
        },
        if glass { 22.0 } else { 0.0 },
        true,
    );

    deps_card
}

fn mobile_theme_gallery<'a>(app: &'a App) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let theme_card = {
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let mut ids = ThemeId::ALL.to_vec();
        ids.truncate(6);
        for chunk in ids.chunks(2) {
            let mut cells: Vec<Element<'_, Message>> = Vec::new();
            for theme in chunk {
                cells.push(container(theme_preview_card(app, *theme)).width(FillPortion(1)).into());
            }
            if cells.len() == 1 {
                cells.push(space().width(FillPortion(1)).into());
            }
            rows.push(row(cells).spacing(9).width(Fill).into());
        }
        panel_surface(
            app,
            column![
                section_heading(app, "Theme", "palette presets"),
                column(rows).spacing(9).width(Fill),
            ]
            .spacing(10)
            .width(Fill)
            .into(),
            iced::Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
            if glass { 22.0 } else { 0.0 },
            false,
        )
    };

    theme_card
}

fn settings_view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let content_w = (screen_w - H_PAD * 2.0).max(280.0);

    let subtitle = if glass {
        "Appearance, storage, Marketplace and updates".to_string()
    } else {
        "appearance / storage / marketplace / updates".to_string()
    };
    let title = if glass { "Settings" } else { "System Config" };
    let version_extra: Element<'_, Message> = row![
        space().width(Fill),
        status_badge(app, format!("v{APP_VERSION}"), BadgeTone::Muted),
    ]
    .width(Fill)
    .into();
    let header = header_card(app, title, subtitle, Some(version_extra));
    let marketplace_card = panel_surface(
        app,
        column![
            section_heading(app, "Marketplace & Updates", "plugins / themes / release notes"),
            text(if glass {
                "Plugins, themes, yt-dlp runtime dependencies, and What's New now live in Marketplace."
            } else {
                "> plugins / themes / yt-dlp deps / what's new live in marketplace"
            })
            .size(if glass { 12.0 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
            row![
                container(action_button(
                    app,
                    "settings-open-marketplace",
                    Some(icons::STORE),
                    if glass { "Marketplace" } else { "[ MARKETPLACE ]" },
                    mode_variant(glass, false, true),
                    Fill,
                    true,
                    Some(Message::OpenMarketplacePlugins),
                ))
                .width(FillPortion(1)),
                container(action_button(
                    app,
                    "settings-open-whatsnew",
                    Some(icons::SPARKLES),
                    if glass { "What's New" } else { "[ WHAT'S NEW ]" },
                    mode_variant(glass, false, false),
                    Fill,
                    true,
                    Some(Message::OpenChangelog),
                ))
                .width(FillPortion(1)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        ]
        .spacing(9)
        .width(Fill)
        .into(),
        iced::Padding {
            top: 12.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        },
        if glass { 22.0 } else { 0.0 },
        false,
    );

    // ---- Appearance mini-preview cards ----
    let appearance_card = {
        let glass_active = mode == UiMode::Glass;
        let glass_preview = mode_preview_card(app, UiMode::Glass, glass_active);
        let terminal_preview = mode_preview_card(app, UiMode::Terminal, !glass_active);
        let cards = row![
            container(glass_preview).width(FillPortion(1)),
            container(terminal_preview).width(FillPortion(1)),
        ]
        .spacing(9)
        .width(Fill);
        let effects_enabled = app.settings.glass_effects;
        let animations_enabled = app.settings.animations_enabled;
        let toggles = row![
            action_button(
                app,
                "settings-glass-effects",
                None,
                if glass {
                    if effects_enabled { "Glass effects: On" } else { "Glass effects: Off" }
                } else if effects_enabled {
                    "[ GLASS FX : ON ]"
                } else {
                    "[ GLASS FX : OFF ]"
                },
                mode_variant(glass, effects_enabled, false),
                Fill,
                true,
                Some(Message::SetGlassEffects(!effects_enabled)),
            ),
            action_button(
                app,
                "settings-animations",
                None,
                if glass {
                    if animations_enabled { "Animations: On" } else { "Animations: Off" }
                } else if animations_enabled {
                    "[ MOTION : ON ]"
                } else {
                    "[ MOTION : OFF ]"
                },
                mode_variant(glass, animations_enabled, false),
                Fill,
                true,
                Some(Message::SetAnimations(!animations_enabled)),
            ),
        ]
        .spacing(8)
        .width(Fill);
        let cards: Element<'_, Message> = cards.into();
        let toggles: Element<'_, Message> = toggles.into();
        panel_surface(
            app,
            column![
                section_heading(app, "Appearance", "interface style"),
                cards,
                toggles,
            ]
            .spacing(10)
            .width(Fill)
            .into(),
            iced::Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
            if glass { 22.0 } else { 0.0 },
            false,
        )
    };

    let theme_card = mobile_theme_gallery(app);

    // ---- Storage & maintenance ----
    let plugin_card = {
        let toggle_row = |label: &'static str, sub: &'static str, toggle_id: &'static str, enabled: bool, msg: Message| -> Element<'_, Message> {
            row![
                column![
                    text(label)
                        .size(if glass { 13.5 } else { 12.5 })
                        .font(ui_weight(mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text_bright } else { t.text_bright })),
                    text(sub)
                        .size(if glass { 11.0 } else { 10.0 })
                        .font(ui_regular(mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                ]
                .spacing(2)
                .width(Fill),
                anim_toggle_switch(app, toggle_id, enabled, msg),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill)
            .into()
        };
        let data_path = fit_text(
            &app.paths.data_dir.to_string_lossy(),
            content_w - 70.0,
            11.0,
            true,
        );
        panel_surface(
            app,
            column![
                section_heading(app, "Storage & Maintenance", "covers / local data"),
                toggle_row(
                    "Save album cover cache",
                    "cached locally until cleared",
                    "toggle-save-cover-cache",
                    app.settings.save_album_cover_cache,
                    Message::SetSaveAlbumCoverCache(!app.settings.save_album_cover_cache),
                ),
                row![
                    text(format!(
                        "Album cover cache: {}",
                        crate::backend::storage::cover_cache::format_cover_cache_stats(app.cover_cache_stats)
                    ))
                    .size(if glass { 11.0 } else { 10.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .width(Fill),
                    action_button(
                        app,
                        "settings-clear-cover-cache",
                        Some(icons::TRASH),
                        if glass { "Clear" } else { "[ CLEAR ]" },
                        mode_variant(glass, false, false),
                        Length::Shrink,
                        true,
                        Some(Message::ClearAlbumCoverCache),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill),
                container(
                    column![
                        text(if glass { "App data" } else { "> APP DATA" })
                            .size(if glass { 11.0 } else { 10.0 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_muted })),
                        text(data_path)
                            .size(if glass { 11.0 } else { 10.0 })
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_dim }))
                            .wrapping(Wrapping::None),
                    ]
                    .spacing(2)
                    .width(Fill),
                )
                .padding(iced::Padding {
                    top: 8.0,
                    right: 10.0,
                    bottom: 8.0,
                    left: 10.0,
                })
                .width(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.input.with_alpha(0.55)
                    } else {
                        t.input
                    }))),
                    border: Border {
                        color: c(if glass { g.border } else { t.border }),
                        width: 1.0,
                        radius: if glass { 12.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                }),
                action_button(
                    app,
                    "settings-scan-device-audio",
                    Some(icons::SEARCH),
                    if app.device_audio_scanning {
                        if glass { "Scanning device audio…" } else { "[ SCANNING DEVICE AUDIO… ]" }
                    } else if glass {
                        "Scan all device audio"
                    } else {
                        "[ SCAN ALL DEVICE AUDIO ]"
                    },
                    mode_variant(glass, false, false),
                    Fill,
                    !app.device_audio_scanning,
                    if app.device_audio_scanning {
                        None
                    } else {
                        Some(Message::MobileScanDeviceAudio)
                    },
                ),
                action_button(
                    app,
                    "settings-recover",
                    Some(icons::REFRESH_CW),
                    if glass { "Recover managed media" } else { "[ RECOVER MANAGED MEDIA ]" },
                    mode_variant(glass, false, false),
                    Fill,
                    true,
                    Some(Message::RecoverRequested),
                ),
                action_button(
                    app,
                    "settings-close-app",
                    Some(icons::X),
                    if glass { "Close App" } else { "[ CLOSE APP ]" },
                    ButtonKind::Danger,
                    Fill,
                    true,
                    Some(Message::MobileCloseApp),
                ),
            ]
            .spacing(11)
            .width(Fill)
            .into(),
            iced::Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            },
            if glass { 22.0 } else { 0.0 },
            false,
        )
    };

    let scroll_content = column![
        header,
        marketplace_card,
        appearance_card,
        theme_card,
        plugin_card,
        space().height(10),
    ]
    .spacing(10)
    .width(Fill)
    .padding(iced::Padding {
        top: 6.0,
        right: H_PAD,
        bottom: 10.0,
        left: H_PAD,
    });
    mscroll(scroll_content, t, mode)
        .id(iced::widget::Id::new("aurora-mobile-settings-scroll"))
        .height(Fill)
        .width(Fill)
        .into()
}

fn section_heading<'a>(app: &'a App, title: &str, hint: &str) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let heading = if glass {
        title.to_string()
    } else {
        format!("> {}", title.to_uppercase())
    };
    let hint_text = if glass {
        hint.to_string()
    } else {
        format!("// {}", hint.to_uppercase())
    };
    row![
        text(heading)
            .size(if glass { 15.5 } else { 12.5 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text_bright } else { t.text_bright })),
        space().width(Fill),
        text(hint_text)
            .size(if glass { 10.5 } else { 9.5 })
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted })),
    ]
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}

fn mode_preview_card<'a>(app: &'a App, target: UiMode, active: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let is_glass_target = target == UiMode::Glass;
    let (title, subtitle) = if is_glass_target {
        (
            if glass { "Liquid Glass" } else { "LIQUID GLASS" },
            if glass { "Translucent layered depth" } else { "glass // translucent depth" },
        )
    } else {
        (
            if glass { "Audio Terminal" } else { "AUDIO TERMINAL" },
            if glass { "Monospace console clarity" } else { "console // monospace clarity" },
        )
    };
    let preview: Element<'a, Message> = if is_glass_target {
        let g = t.glass;
        let bg_top = t.bg.mix(g.aurora_1, 0.55).mix(t.glass.accent_soft, 0.35);
        let bg_bottom = t.bg.mix(g.aurora_2, 0.35);
        let card_bg = g.surface_strong;
        let pill_bg = g.accent;
        let card = column![
            row![
                container(space())
                    .width(46.0)
                    .height(8.0)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(g.text_bright.with_alpha(0.85)))),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                space().width(Fill),
                container(space())
                    .width(20.0)
                    .height(8.0)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(pill_bg.with_alpha(0.85)))),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            ]
            .width(Fill),
            container(
                row![
                    container(space())
                        .width(22.0)
                        .height(22.0)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(c(pill_bg.with_alpha(0.75)))),
                            border: Border {
                                radius: 7.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    column![
                        container(space())
                            .width(64.0)
                            .height(6.0)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c(g.text.with_alpha(0.75)))),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        container(space())
                            .width(42.0)
                            .height(5.0)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c(g.text_muted.with_alpha(0.65)))),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                    ]
                    .spacing(4)
                    .width(Fill),
                ]
                .spacing(7)
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .padding(7)
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(card_bg.with_alpha(0.78)))),
                border: Border {
                    color: c(g.border_strong),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        ]
        .spacing(6)
        .padding(8)
        .width(Fill);
        container(card)
            .width(Fill)
            .height(Length::Fixed(80.0))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    gradient::Linear::new(0.9).add_stops([
                        gradient::ColorStop {
                            offset: 0.0,
                            color: c(bg_top),
                        },
                        gradient::ColorStop {
                            offset: 1.0,
                            color: c(bg_bottom),
                        },
                    ]),
                ))),
                border: Border {
                    color: c(g.border_strong),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
            .into()
    } else {
        let preview_bg = t.bg.mix(Rgba::rgb(0, 0, 0), 0.15);
        let accent = if glass {
            t.border_bright
        } else {
            t.border_bright
        };
        container(
            column![
                text("> aurora --play")
                    .size(10.5)
                    .font(ui_regular(UiMode::Terminal))
                    .color(c(accent)),
                text(" 01 track.mp3")
                    .size(9.5)
                    .font(ui_regular(UiMode::Terminal))
                    .color(c(t.text_muted)),
                row![
                    container(space())
                        .width(8.0)
                        .height(8.0)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(c(accent))),
                            ..Default::default()
                        }),
                    text("READY")
                        .size(8.5)
                        .font(ui_regular(UiMode::Terminal))
                        .color(c(accent.with_alpha(0.8))),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            ]
            .spacing(4)
            .padding(9)
            .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(80.0))
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(preview_bg))),
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
    };
    let fg = if active {
        if glass {
            t.glass.accent
        } else {
            t.border_bright
        }
    } else if glass {
        t.glass.text_bright
    } else {
        t.text_bright
    };
    let body = column![
        preview,
        row![
            text(title)
                .size(if glass { 13.0 } else { 11.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(fg)),
            space().width(Fill),
            if active {
                icon(
                    icons::CHECK,
                    14.0,
                    c(if glass { t.glass.accent } else { t.border_bright }),
                )
            } else {
                Element::from(space().width(0))
            },
        ]
        .align_y(Alignment::Center)
        .width(Fill),
        text(subtitle.to_string())
            .size(if glass { 10.0 } else { 9.5 })
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
    ]
    .spacing(5)
    .width(Fill);
    card_button(
        app,
        if is_glass_target {
            "mode-preview-glass"
        } else {
            "mode-preview-terminal"
        },
        active,
        iced::Padding {
            top: 8.0,
            right: 8.0,
            bottom: 9.0,
            left: 8.0,
        },
        Some(Message::SetUiMode(target)),
        body.into(),
    )
}

fn theme_preview_card<'a>(app: &'a App, theme: ThemeId) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let preset = theme.preset();
    let selected = app.settings.theme == theme;
    let bg = crate::theme::hex(preset.background);
    let panel = crate::theme::hex(preset.swatches[1]);
    let accent = crate::theme::hex(preset.accent);
    let preview = container(
        column![
            row![
                container(space())
                    .width(28.0)
                    .height(7.0)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(accent))),
                        border: Border {
                            radius: if glass { 999.0.into() } else { 0.0.into() },
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                space().width(Fill),
                row![
                    container(space()).width(7.0).height(7.0).style(move |_| container::Style {
                        background: Some(Background::Color(c(accent))),
                        ..Default::default()
                    }),
                    container(space()).width(7.0).height(7.0).style(move |_| container::Style {
                        background: Some(Background::Color(c(crate::theme::hex(preset.swatches[3])))),
                        ..Default::default()
                    }),
                ]
                .spacing(3),
            ]
            .width(Fill),
            container(space())
                .width(Fill)
                .height(7.0)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(panel))),
                    border: Border {
                        color: c(accent.with_alpha(0.4)),
                        width: 1.0,
                        radius: if glass { 4.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                }),
        ]
        .spacing(5)
        .padding(8)
        .width(Fill),
    )
    .width(Fill)
    .height(Length::Fixed(54.0))
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Gradient(iced::Gradient::Linear(
            gradient::Linear::new(0.9).add_stops([
                gradient::ColorStop {
                    offset: 0.0,
                    color: c(bg.mix(accent, 0.25)),
                },
                gradient::ColorStop {
                    offset: 1.0,
                    color: c(bg),
                },
            ]),
        ))),
        border: Border {
            color: c(accent.with_alpha(0.35)),
            width: 1.0,
            radius: if glass { 10.0.into() } else { 0.0.into() },
        },
        ..Default::default()
    });
    let body = column![
        preview,
        row![
            text(if glass {
                preset.name.to_string()
            } else {
                preset.name.to_uppercase()
            })
            .size(if glass { 12.5 } else { 11.0 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if selected {
                if glass { t.glass.accent } else { t.border_bright }
            } else if glass {
                t.glass.text
            } else {
                t.text
            })),
            space().width(Fill),
            if selected {
                icon(
                    icons::CHECK,
                    13.0,
                    c(if glass { t.glass.accent } else { t.border_bright }),
                )
            } else {
                Element::from(space().width(0))
            },
        ]
        .align_y(Alignment::Center)
        .width(Fill),
        text(preset.description.to_string())
            .size(if glass { 9.8 } else { 9.0 })
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
    ]
    .spacing(4)
    .width(Fill);
    card_button(
        app,
        &format!("theme-{:?}", theme).to_lowercase(),
        selected,
        iced::Padding {
            top: 7.0,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        },
        Some(Message::SetTheme(theme)),
        body.into(),
    )
}

// ---------------------------------------------------------------------------
// Floating mini-player + bottom navigation
// ---------------------------------------------------------------------------

fn remote_device_pill(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let host = app.remote_display_name();
    let status_text = if let Some(upload) = &app.remote_upload {
        format!("Sending to {}… {}%", fit_text(&host, 110.0, 11.0, !glass), upload.percent())
    } else if let Some(status) = &app.remote_status {
        fit_text(status, 190.0, 11.0, !glass)
    } else {
        format!("Playing on {}", fit_text(&host, 150.0, 11.5, !glass))
    };
    let shell = row![
        icon(
            icons::GLOBE,
            14.0,
            c(if glass { g.accent } else { t.border_bright })
        ),
        text(status_text)
            .size(if glass { 11.5 } else { 10.5 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright }))
            .wrapping(Wrapping::None)
            .width(Fill),
        action_button(
            app,
            "device-pill-open",
            None,
            if glass { "Controls" } else { "[ PC ]" },
            mode_variant(glass, false, false),
            Length::Shrink,
            true,
            Some(Message::MobileOpenRemote),
        ),
        action_button(
            app,
            "device-pill-phone",
            None,
            if glass { "This phone" } else { "[ PHONE ]" },
            mode_variant(glass, false, true),
            Length::Shrink,
            true,
            Some(Message::RemoteDisconnect),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);
    container(
        container(shell)
            .padding(if glass { [4, 8] } else { [4, 6] })
            .width(Fill)
            .style(move |_| {
                let mut style = panel_style(t, mode, false);
                if glass {
                    style.border.radius = 14.0.into();
                }
                style
            }),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 10.0,
        bottom: 4.0,
        left: 10.0,
    })
    .width(Fill)
    .into()
}

fn remote_mini_player(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let bar_w = (screen_w - 20.0).max(200.0);
    let inner_w = (bar_w - 24.0).max(120.0);
    let snapshot = app.remote_client.snapshot.as_ref();
    let track = snapshot.and_then(|snapshot| snapshot.track.as_ref());
    let playing = snapshot.map(|snapshot| snapshot.playing).unwrap_or(false);
    let title_raw = track
        .map(|track| track.title.as_str())
        .unwrap_or("PC is idle");
    let artist_raw = track
        .map(|track| track.artist.as_str())
        .unwrap_or("Connected to PC");
    let title = fit_text(title_raw, inner_w - 54.0 - 104.0, 14.0, !glass);
    let artist = fit_text(artist_raw, inner_w - 54.0 - 104.0, 11.5, !glass);
    let art = remote_art(app, 46.0);
    let info_text = column![
        text(title)
            .size(if glass { 14.0 } else { 13.0 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright }))
            .wrapping(Wrapping::None),
        text(format!("{} · {}", app.remote_display_name(), artist))
            .size(if glass { 11.0 } else { 10.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::None),
    ]
    .spacing(2)
    .width(Fill);
    let info_button = button(
        container(row![art, info_text].spacing(10).align_y(Alignment::Center).width(Fill))
            .padding(iced::Padding {
                top: 2.0,
                right: 2.0,
                bottom: 2.0,
                left: 2.0,
            }),
    )
    .padding(0)
    .width(Fill)
    .on_press(tap("mini-open", Message::MobileOpenRemote))
    .style(|_, _| button::Style {
        background: None,
        text_color: Color::WHITE,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    });
    let play_icon = if playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let controls = row![
        icon_button(
            app,
            "mini-play",
            play_icon,
            17.0,
            44.0,
            mode_variant(glass, false, true),
            true,
            false,
            Some(Message::RemoteCommand {
                command: "toggle".to_string(),
                value: None,
            }),
        ),
        icon_button(
            app,
            "mini-next",
            icons::SKIP_FORWARD,
            18.0,
            42.0,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::RemoteCommand {
                command: "next".to_string(),
                value: None,
            }),
        ),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    let duration = snapshot.map(|snapshot| snapshot.duration_ms as f64 / 1000.0).unwrap_or(0.0);
    let position = app.remote_position_secs().clamp(0.0, duration.max(0.0));
    let ratio = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let fill_w = ((inner_w + 20.0) * ratio).max(0.0);
    let progress = container(
        row![
            container(space())
                .width(Length::Fixed(fill_w))
                .height(Length::Fixed(2.5))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.accent
                    } else {
                        t.border_bright
                    }))),
                    border: Border {
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            space().width(Fill),
        ]
        .width(Fill)
        .height(Length::Fixed(2.5)),
    )
    .width(Fill)
    .height(Length::Fixed(2.5))
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass { g.input } else { t.input }))),
        border: Border::default(),
        ..Default::default()
    });
    let shell = column![
        row![info_button, controls]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        container(progress).padding(iced::Padding {
            top: 7.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }),
    ]
    .spacing(0)
    .width(Fill);
    let style_card = move |_: &Theme| {
        if glass {
            let mut s = panel_style(t, mode, effects);
            s.border.radius = 22.0.into();
            s.shadow = Shadow {
                color: c(g.shadow),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 24.0,
            };
            s
        } else {
            panel_style(t, mode, false)
        }
    };
    container(
        container(shell)
            .padding(iced::Padding {
                top: 8.0,
                right: 10.0,
                bottom: 6.0,
                left: 10.0,
            })
            .style(style_card),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 10.0,
        bottom: 6.0,
        left: 10.0,
    })
    .width(Fill)
    .into()
}

fn mini_player(app: &App) -> Element<'_, Message> {
    if app.is_remote_target() {
        return remote_mini_player(app);
    }
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let bar_w = (screen_w - 20.0).max(200.0);
    let inner_w = (bar_w - 24.0).max(120.0);
    let track = app.current.as_ref();
    let track_id = track.map(|track| track.id.as_str());
    let title = track
        .map(|track| fit_text(&display_title(track), inner_w - 54.0 - 104.0, 14.0, !glass))
        .unwrap_or_else(|| "Nothing playing".to_string());
    let artist = track
        .map(|track| fit_text(&track.author, inner_w - 54.0 - 104.0, 11.5, !glass))
        .unwrap_or_default();
    let art = art_tile(app, track_id, 46.0, 12.0);
    let info_text = column![
        text(title)
            .size(if glass { 14.0 } else { 13.0 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright }))
            .wrapping(Wrapping::None),
        row![
            text(artist)
                .size(if glass { 11.5 } else { 10.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::None),
            if app.playback.is_playing {
                container(equalizer_bars(app, 11.0, 2.0, 1.8))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 5.0,
                    })
                    .into()
            } else {
                Element::from(space().width(0))
            },
        ]
        .spacing(0)
        .align_y(Alignment::Center),
    ]
    .spacing(2)
    .width(Fill);
    let info_button = button(
        container(row![art, info_text].spacing(10).align_y(Alignment::Center).width(Fill))
            .padding(iced::Padding {
                top: 2.0,
                right: 2.0,
                bottom: 2.0,
                left: 2.0,
            }),
    )
    .padding(0)
    .width(Fill)
    .on_press(tap("mini-open", Message::MobileOpenNowPlaying))
    .style(|_, _| button::Style {
        background: None,
        text_color: Color::WHITE,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    });
    let play_icon = if app.playback.is_playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let controls = row![
        icon_button(
            app,
            "mini-play",
            play_icon,
            17.0,
            44.0,
            mode_variant(glass, false, true),
            true,
            false,
            Some(Message::PlayPause),
        ),
        icon_button(
            app,
            "mini-next",
            icons::SKIP_FORWARD,
            18.0,
            42.0,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::Next),
        ),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        track.map(|track| track.duration as f64).unwrap_or(0.0)
    };
    let position = app
        .pending_seek
        .map(|value| value as f64)
        .unwrap_or(app.playback.position)
        .clamp(0.0, duration.max(0.0));
    let ratio = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let fill_w = ((inner_w + 20.0) * ratio).max(0.0);
    let progress = container(
        row![
            container(space())
                .width(Length::Fixed(fill_w))
                .height(Length::Fixed(2.5))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(if glass {
                        g.accent
                    } else {
                        t.border_bright
                    }))),
                    border: Border {
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            space().width(Fill),
        ]
        .width(Fill)
        .height(Length::Fixed(2.5)),
    )
    .width(Fill)
    .height(Length::Fixed(2.5))
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(if glass { g.input } else { t.input }))),
        border: Border::default(),
        ..Default::default()
    });

    let shell = column![
        row![info_button, controls]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        container(progress).padding(iced::Padding {
            top: 7.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }),
    ]
    .spacing(0)
    .width(Fill);

    let style_card = move |_: &Theme| {
        if glass {
            let top = t.overlay_tint_top();
            let bottom = t.overlay_tint_bottom();
            container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                        gradient::ColorStop {
                            offset: 0.0,
                            color: c(if effects {
                                top.with_alpha(0.82)
                            } else {
                                g.surface_solid
                            }),
                        },
                        gradient::ColorStop {
                            offset: 1.0,
                            color: c(if effects {
                                bottom.with_alpha(0.88)
                            } else {
                                g.surface_solid.mix(t.bg, 0.25)
                            }),
                        },
                    ]),
                ))),
                border: Border {
                    color: c(if effects { t.overlay_rim() } else { g.border_strong }),
                    width: 1.0,
                    radius: 22.0.into(),
                },
                shadow: Shadow {
                    color: c(g.shadow),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                },
                snap: true,
            }
        } else {
            container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.panel))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    };

    container(
        container(shell)
            .padding(iced::Padding {
                top: 8.0,
                right: 10.0,
                bottom: 6.0,
                left: 10.0,
            })
            .style(style_card),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 10.0,
        bottom: 6.0,
        left: 10.0,
    })
    .width(Fill)
    .into()
}

fn bottom_nav(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let g = t.glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let bar_inner_w = (screen_w - 20.0 - 12.0).max(220.0);
    let tab_w = bar_inner_w / 4.0;
    let nav_pos = app.mobile_nav_pill.clamp(0.0, 3.0);
    let indicator_x = nav_pos * tab_w;
    let indicator: Element<'_, Message> = row![
        space().width(Length::Fixed(indicator_x)),
        container(space())
            .width(Length::Fixed((tab_w - 4.0).max(24.0)))
            .height(Length::Fixed(54.0))
            .style(move |_| {
                if glass {
                    container::Style {
                        background: Some(Background::Color(c(if effects {
                            g.accent_soft
                        } else {
                            g.row_hover
                        }))),
                        border: Border {
                            color: c(if effects {
                                g.accent.with_alpha(0.35)
                            } else {
                                g.border_strong
                            }),
                            width: 1.0,
                            radius: 18.0.into(),
                        },
                        shadow: Shadow {
                            color: c(if effects {
                                g.accent_glow.with_alpha(0.45)
                            } else {
                                g.highlight.with_alpha(0.10)
                            }),
                            offset: Vector::new(0.0, 2.0),
                            blur_radius: if effects { 14.0 } else { 0.0 },
                        },
                        ..Default::default()
                    }
                } else {
                    container::Style {
                        background: Some(Background::Color(c(t.hover))),
                        border: Border {
                            color: c(t.border_bright),
                            width: 1.0,
                            radius: 0.0.into(),
                        },
                        ..Default::default()
                    }
                }
            }),
    ]
    .width(Fill)
    .height(Fill)
    .align_y(Alignment::Center)
    .padding(iced::Padding {
        top: 0.0,
        right: 2.0,
        bottom: 0.0,
        left: 2.0,
    })
    .into();

    let items: [(&'static [u8], &'static str, &'static str, Route, bool); 4] = [
        (
            icons::LIBRARY,
            "Library",
            "LIBRARY",
            Route::Library,
            matches!(app.route, Route::Home | Route::Library | Route::Track(_)),
        ),
        (
            icons::SEARCH,
            "Search",
            "SEARCH",
            Route::Search,
            matches!(app.route, Route::Search),
        ),
        (
            icons::LIST_MUSIC,
            "Playlists",
            "PLAYLISTS",
            Route::Playlists,
            matches!(app.route, Route::Playlists),
        ),
        (
            icons::SETTINGS,
            "Settings",
            "SETTINGS",
            Route::Settings,
            matches!(app.route, Route::Settings | Route::Marketplace | Route::Developers),
        ),
    ];
    let buttons: Vec<Element<'_, Message>> = items
        .into_iter()
        .map(|(svg, label_glass, label_term, route, active)| {
            let id = format!("nav-{}", label_glass.to_lowercase());
            let p = pulse(app, &id);
            let color = if active {
                c(if glass { g.accent } else { t.border_bright })
            } else if glass {
                c(g.text_muted)
            } else {
                c(t.text_muted)
            };
            let label = if glass { label_glass } else { label_term };
            let icon_size = 20.0 + if glass && active { 1.5 * p } else { 0.0 };
            let content = column![
                icon(svg, icon_size, color),
                text(label)
                    .size(if glass { 10.5 } else { 9.5 })
                    .font(ui_weight(mode, if active {
                        iced::font::Weight::Semibold
                    } else {
                        iced::font::Weight::Medium
                    }))
                    .color(color)
                    .wrapping(Wrapping::None),
            ]
            .spacing(4)
            .align_x(Alignment::Center);
            let on_press = if active && route == Route::Library {
                None
            } else {
                Some(tap(id.clone(), Message::Route(route)))
            };
            button(
                container(content)
                    .width(Fill)
                    .height(Length::Fixed(54.0))
                    .center_x(Fill)
                    .center_y(Length::Fixed(54.0)),
            )
            .on_press_maybe(on_press)
            .padding(0)
            .width(Fill)
            .height(Length::Fixed(54.0))
            .style(move |_, status| {
                let pressed = matches!(status, button::Status::Pressed);
                button::Style {
                    background: if pressed {
                        Some(Background::Color(c(if glass {
                            g.row_hover.with_alpha(0.45)
                        } else {
                            t.hover.with_alpha(0.55)
                        })))
                    } else {
                        None
                    },
                    text_color: color,
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .into()
        })
        .collect();

    let nav_inner = stack(vec![
        indicator,
        row(buttons).spacing(0).width(Fill).height(Fill).into(),
    ])
    .width(Fill)
    .height(Length::Fixed(54.0));

    let style_bar = move |_: &Theme| {
        if glass {
            let top = t.overlay_tint_top();
            let bottom = t.overlay_tint_bottom();
            container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    gradient::Linear::new(std::f32::consts::FRAC_PI_2).add_stops([
                        gradient::ColorStop {
                            offset: 0.0,
                            color: c(if effects {
                                top.with_alpha(0.82)
                            } else {
                                g.surface_solid
                            }),
                        },
                        gradient::ColorStop {
                            offset: 1.0,
                            color: c(if effects {
                                bottom.with_alpha(0.90)
                            } else {
                                g.surface_solid.mix(t.bg, 0.30)
                            }),
                        },
                    ]),
                ))),
                border: Border {
                    color: c(if effects { t.overlay_rim() } else { g.border_strong }),
                    width: 1.0,
                    radius: 24.0.into(),
                },
                shadow: Shadow {
                    color: c(g.shadow),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 26.0,
                },
                snap: true,
            }
        } else {
            container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.panel))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    };

    container(
        container(nav_inner)
            .padding(iced::Padding {
                top: 4.0,
                right: 6.0,
                bottom: 4.0,
                left: 6.0,
            })
            .style(style_bar),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 10.0,
        bottom: 6.0,
        left: 10.0,
    })
    .width(Fill)
    .into()
}

// ---------------------------------------------------------------------------
// Now Playing (full-screen sheet)
// ---------------------------------------------------------------------------

fn now_playing_layer(
    app: &App,
    ease: f32,
    offset: f32,
    total_h: f32,
) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let insets = app.safe_insets;
    let screen_w = app.window_size.width.max(360.0) - insets.left - insets.right;
    let screen_h = app.window_size.height.max(640.0);
    let _ = total_h;
    let lyrics_open = app.lyrics.open;
    let queue_open = app.mobile_queue_open;
    let lyrics_t = anim(app, "mobile:lyrics");
    let queue_t = anim(app, "mobile:queue");
    let compact = lyrics_open || queue_open || lyrics_t > 0.02 || queue_t > 0.02;

    let track = app.current.as_ref();
    let track_id = track.map(|track| track.id.as_str());
    let title_raw = track
        .map(display_title)
        .unwrap_or_else(|| "Nothing playing".to_string());
    let artist = track
        .map(|track| track.author.clone())
        .unwrap_or_default();
    let album = track.and_then(|track| track.album.clone());
    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        track.map(|track| track.duration as f64).unwrap_or(0.0)
    };
    let position = app
        .pending_seek
        .map(|value| value as f64)
        .unwrap_or(app.playback.position)
        .clamp(0.0, duration.max(0.0));
    let full_art = (screen_w - 76.0).clamp(190.0, 300.0) * (0.90 + 0.10 * ease);
    let panel_transition =
        crate::state::ease_out_cubic(lyrics_t.max(queue_t).clamp(0.0, 1.0));
    let compact_cap = (screen_w - 150.0).clamp(120.0, 230.0);
    let art_size = if compact {
        68.0 + (compact_cap - 68.0) * (1.0 - panel_transition)
    } else {
        full_art
    };
    let meta_w = if compact {
        (screen_w - 44.0 - 68.0 - 12.0).max(120.0)
    } else {
        (screen_w - 48.0).max(220.0)
    };
    let title_size = if compact {
        if glass { 16.0 } else { 14.0 }
    } else if glass {
        22.0
    } else {
        19.0
    };
    let artist_size = if compact {
        if glass { 11.5 } else { 10.5 }
    } else if glass {
        14.0
    } else {
        12.0
    };
    let title_fit = fit_text(
        &title_raw,
        meta_w * if compact { 1.55 } else { 1.80 },
        title_size,
        !glass,
    );
    let artist_line = if let Some(album) = album.filter(|album| !album.trim().is_empty()) {
        format!("{artist} · {album}")
    } else if artist.trim().is_empty() {
        "Local audio".to_string()
    } else {
        artist.clone()
    };
    let artist_fit = fit_text(&artist_line, meta_w, artist_size, !glass);

    let grab_handle = container(space())
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(4.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass {
                t.glass.text_muted.with_alpha(0.55)
            } else {
                t.border_bright.with_alpha(0.55)
            }))),
            border: Border {
                radius: if glass { 999.0.into() } else { 0.0.into() },
                ..Default::default()
            },
            ..Default::default()
        });

    let header = row![
        icon_button(
            app,
            "np-back",
            icons::ARROW_LEFT,
            18.0,
            38.0,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::MobileCloseNowPlaying),
        ),
        text(if glass { "Now Playing" } else { "> NOW PLAYING" })
            .size(if glass { 14.0 } else { 12.0 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { t.glass.text_bright } else { t.text_bright }))
            .width(Fill),
        if app.playback.is_playing {
            container(equalizer_bars(app, 16.0, 2.6, 2.2))
                .padding(iced::Padding {
                    top: 0.0,
                    right: 2.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .into()
        } else {
            Element::from(space().width(0))
        },
    ]
    .spacing(7)
    .align_y(Alignment::Center)
    .width(Fill);

    let artwork: Element<'_, Message> = now_playing_art(app, track_id, art_size);
    let swipe_inner: Element<'_, Message> = if compact {
        row![
            artwork,
            column![
                text(title_fit.clone())
                    .size(title_size)
                    .font(ui_weight(mode, iced::font::Weight::Bold))
                    .color(c(if glass { t.glass.text_bright } else { t.text_bright }))
                    .wrapping(Wrapping::None)
                    .width(Fill),
                text(artist_fit.clone())
                    .size(artist_size)
                    .font(ui_regular(mode))
                    .color(c(if glass { t.glass.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::None)
                    .width(Fill),
            ]
            .spacing(2)
            .width(Fill)
            .align_x(Alignment::Start),
        ]
        .spacing(11)
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        container(artwork).width(Fill).center_x(Fill).into()
    };
    let top_zone: Element<'_, Message> = column![
        container(grab_handle).width(Fill).center_x(Fill),
        header,
        swipe_inner,
    ]
    .spacing(6)
    .width(Fill)
    .into();
    let swipe_zone = swipe_down(top_zone, true, app.mobile_sheet_gesture.clone());

    let titles = column![
        text(title_fit)
            .size(title_size)
            .font(ui_weight(mode, iced::font::Weight::Bold))
            .color(c(if glass { t.glass.text_bright } else { t.text_bright }))
            .align_x(Alignment::Center)
            .wrapping(Wrapping::Word)
            .width(Fill),
        text(artist_fit)
            .size(artist_size)
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted }))
            .align_x(Alignment::Center)
            .wrapping(Wrapping::None)
            .width(Fill),
    ]
    .spacing(2)
    .width(Fill);

    let seek = slider(
        0.0..=duration.max(1.0) as f32,
        position as f32,
        Message::SeekChanged,
    )
    .step(0.25_f32)
    .on_release(Message::SeekCommit)
    .style(mobile_slider_style(t, mode))
    .width(Fill);
    let time_size = if compact {
        if glass { 10.5 } else { 10.0 }
    } else if glass {
        12.0
    } else {
        11.0
    };
    let times = row![
        text(format_time(position))
            .size(time_size)
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted })),
        space().width(Fill),
        text(format_time(duration))
            .size(time_size)
            .font(ui_regular(mode))
            .color(c(if glass { t.glass.text_muted } else { t.text_muted })),
    ]
    .width(Fill);
    let seek_block = column![
        container(seek).padding(iced::Padding {
            top: 0.0,
            right: -4.0,
            bottom: 0.0,
            left: -4.0,
        }),
        times,
    ]
    .spacing(if compact { 0.0 } else { 2.0 })
    .width(Fill);

    let play_icon = if app.playback.is_playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let (side_btn, prev_btn, play_btn, side_icon) = if compact {
        (38.0, 42.0, 52.0, 18.0)
    } else {
        (44.0, 48.0, 62.0, 20.0)
    };
    let transport_row = row![
        icon_button(
            app,
            "np-shuffle",
            icons::SHUFFLE,
            side_icon,
            side_btn,
            mode_variant(glass, app.shuffle, false),
            true,
            app.shuffle,
            Some(Message::ToggleShuffle),
        ),
        icon_button(
            app,
            "np-prev",
            icons::SKIP_BACK,
            20.0,
            prev_btn,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::Previous),
        ),
        icon_button(
            app,
            "np-play",
            play_icon,
            if compact { 22.0 } else { 24.0 },
            play_btn,
            mode_variant(glass, false, true),
            true,
            false,
            Some(Message::PlayPause),
        ),
        icon_button(
            app,
            "np-next",
            icons::SKIP_FORWARD,
            20.0,
            prev_btn,
            mode_variant(glass, false, false),
            true,
            false,
            Some(Message::Next),
        ),
        icon_button(
            app,
            "np-repeat",
            match app.repeat {
                crate::state::RepeatMode::One => icons::REPEAT_ONE,
                _ => icons::REPEAT,
            },
            side_icon,
            side_btn,
            mode_variant(glass, app.repeat != crate::state::RepeatMode::Off, false),
            true,
            app.repeat != crate::state::RepeatMode::Off,
            Some(Message::CycleRepeat),
        ),
    ]
    .spacing(if compact { 4.0 } else { 8.0 })
    .align_y(Alignment::Center);
    let transport = container(transport_row)
        .center_x(Fill)
        .width(Fill);

    let actions = row![
        container(action_button(
            app,
            "np-lyrics-toggle",
            Some(icons::AUDIO_LINES),
            if glass {
                if lyrics_open { "Hide lyrics" } else { "Lyrics" }
            } else {
                "[ LYRICS ]"
            },
            mode_variant(glass, lyrics_open, false),
            Fill,
            true,
            Some(if lyrics_open { Message::CloseLyrics } else { Message::OpenLyrics }),
        ))
        .width(FillPortion(1)),
        container(action_button(
            app,
            "np-queue-toggle",
            Some(icons::LIST_MUSIC),
            if glass {
                if queue_open { "Hide queue" } else { "Queue" }
            } else {
                "[ QUEUE ]"
            },
            mode_variant(glass, queue_open, false),
            Fill,
            true,
            Some(Message::MobileToggleQueue),
        ))
        .width(FillPortion(1)),
        container(action_button(
            app,
            "np-collapse",
            Some(icons::CHEVRON_DOWN),
            if glass { "Collapse" } else { "[ CLOSE ]" },
            mode_variant(glass, false, false),
            Fill,
            true,
            Some(Message::MobileCloseNowPlaying),
        ))
        .width(FillPortion(1)),
    ]
    .spacing(if compact { 5.0 } else { 7.0 })
    .width(Fill);

    let mut body = column![swipe_zone]
        .spacing(if compact { 7.0 } else { 12.0 })
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .padding(iced::Padding {
            top: 0.0,
            right: 20.0,
            bottom: 10.0,
            left: 20.0,
        });
    if !compact {
        body = body.push(titles);
    }
    body = body.push(seek_block);
    body = body.push(transport);
    body = body.push(actions);
    if queue_open || queue_t > 0.02 {
        let progress = if app.settings.animations_enabled {
            crate::state::ease_out_cubic(queue_t.clamp(0.0, 1.0))
        } else {
            1.0
        };
        body = body.push(
            container(reveal_height(
                container(queue_panel(app, queue_t))
                    .height(Fill)
                    .width(Fill),
                progress,
            ))
            .height(Fill)
            .width(Fill),
        );
    }
    if lyrics_open || lyrics_t > 0.02 {
        let progress = if app.settings.animations_enabled {
            crate::state::ease_out_cubic(lyrics_t.clamp(0.0, 1.0))
        } else {
            1.0
        };
        body = body.push(
            container(reveal_height(
                container(lyrics_panel(app, lyrics_t))
                    .height(Fill)
                    .width(Fill),
                progress,
            ))
            .height(Fill)
            .width(Fill),
        );
    }

    let safe_content = container(body)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding {
            top: insets.top + 4.0,
            right: insets.right,
            bottom: insets.bottom + 4.0,
            left: insets.left,
        });

    let sheet = stack(vec![
        ambient_background(app, true),
        safe_content.into(),
    ])
    .width(Fill)
    .height(Fill);

    column![
        space().height(Length::Fixed(offset.max(0.0))),
        container(sheet)
            .width(Fill)
            .height(Length::Fixed(screen_h))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.bg))),
                border: Border {
                    color: if glass {
                        c(t.overlay_rim())
                    } else {
                        c(t.border_bright)
                    },
                    width: if offset > 0.5 { 1.0 } else { 0.0 },
                    radius: if glass && offset > 0.5 {
                        28.0.into()
                    } else {
                        0.0.into()
                    },
                },
                shadow: if glass && offset > 0.5 {
                    Shadow {
                        color: c(t.glass.shadow),
                        offset: Vector::new(0.0, -8.0),
                        blur_radius: 30.0,
                    }
                } else {
                    Shadow::default()
                },
                ..Default::default()
            }),
    ]
    .width(Fill)
    .height(Length::Fixed(screen_h.max(640.0)))
    .clip(true)
    .into()
}

fn now_playing_art<'a>(app: &'a App, track_id: Option<&str>, size: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let effects = glass_effects(app);
    let g = t.glass;
    let r = if glass { 26.0 } else { 0.0 };
    let handle = track_id.and_then(|id| app.thumbnails.get(id));
    let art_opacity = cover_fade_opacity(app);
    let ratio = match handle {
        Some(iced::widget::image::Handle::Rgba { width, height, .. }) => {
            (*width as f32 / (*height).max(1) as f32).clamp(0.5, 2.4)
        }
        _ => 1.0,
    };
    let (frame_w, frame_h) = if (ratio - 1.0).abs() <= 0.12 {
        (size, size)
    } else {
        (size, (size / ratio).clamp(size * 0.52, size * 0.94))
    };
    let inner: Element<'a, Message> = if let Some(handle) = handle {
        image(handle.clone())
            .width(Length::Fixed(frame_w))
            .height(Length::Fixed(frame_h))
            .content_fit(ContentFit::Fill)
            .border_radius(r)
            .opacity(art_opacity)
            .into()
    } else {
        container(icon(
            icons::MUSIC,
            size.min(frame_w) * 0.30,
            c(if glass { g.accent } else { t.text_muted }),
        ))
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .into()
    };
    let frame_style = move |_: &Theme| {
        if glass {
            container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    gradient::Linear::new(0.9).add_stops([
                        gradient::ColorStop {
                            offset: 0.0,
                            color: c(if effects {
                                g.surface_strong
                            } else {
                                g.surface_solid
                            }),
                        },
                        gradient::ColorStop {
                            offset: 1.0,
                            color: c(if effects {
                                g.input.mix(t.glass.accent_soft, 0.35)
                            } else {
                                g.surface_solid
                            }),
                        },
                    ]),
                ))),
                border: Border {
                    color: c(if effects { t.overlay_rim() } else { g.border_strong }),
                    width: 1.0,
                    radius: r.into(),
                },
                shadow: Shadow {
                    color: c(if effects {
                        g.accent_glow.with_alpha(0.55)
                    } else {
                        g.shadow
                    }),
                    offset: Vector::new(0.0, 12.0),
                    blur_radius: if effects { 42.0 } else { 20.0 },
                },
                snap: true,
            }
        } else {
            container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.input))),
                border: Border {
                    color: c(t.border_bright),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    };
    container(
        container(inner)
            .width(Length::Fixed(frame_w))
            .height(Length::Fixed(frame_h))
            .clip(true),
    )
    .width(Length::Fixed(frame_w))
    .height(Length::Fixed(frame_h))
    .clip(true)
    .style(frame_style)
    .into()
}

fn remote_queue_panel(app: &App, t_anim: f32) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w_seed =
        app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let text_w = (screen_w_seed - 44.0 - 2.0 * 14.0 - 2.0 * 12.0 - 40.0 - 12.0 - 36.0).max(80.0);
    let queue = &app.remote_client.queue;
    let remote_playing = app
        .remote_client
        .snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.playing);
    let mono = !glass;
    let mut list = column![].spacing(4).width(Fill);
    if queue.is_empty() {
        list = list.push(
            text(if glass {
                "PC queue is empty. Tap a track on the PC or play one from your phone."
            } else {
                "> pc queue empty"
            })
            .size(if glass { 12.5 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
        );
    }
    for (index, entry) in queue.iter().enumerate() {
        let is_current = app.remote_queue_entry_is_current(entry);
        let title = fit_text(&entry.title, text_w, 13.0, mono);
        let author = fit_text(&entry.artist, text_w, 10.5, mono);
        let row_inner = row![
            icon(
                icons::LIST_MUSIC,
                18.0,
                c(if glass { g.accent } else { t.border_bright })
            ),
            column![
                text(title)
                    .size(if glass { 13.0 } else { 12.0 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(if is_current {
                        if glass { g.accent } else { t.border_bright }
                    } else if glass {
                        g.text_bright
                    } else {
                        t.text_bright
                    }))
                    .wrapping(Wrapping::None),
                text(author)
                    .size(if glass { 10.5 } else { 10.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::None),
            ]
            .spacing(1)
            .width(Fill),
            if is_current && remote_playing {
                equalizer_bars(app, 13.0, 2.2, 1.8)
            } else {
                Element::from(space().width(0))
            },
            icon_button(
                app,
                &format!("remote-queue-remove-{}", index),
                icons::X,
                13.0,
                32.0,
                mode_variant(glass, false, false),
                true,
                false,
                Some(Message::RemoteCommand {
                    command: "remove_queue_index".to_string(),
                    value: Some(serde_json::json!(index)),
                }),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill);
        let btn = button(
            container(row_inner).padding(iced::Padding {
                top: 4.0,
                right: 4.0,
                bottom: 4.0,
                left: 4.0,
            }),
        )
        .padding(0)
        .width(Fill)
        .on_press(Message::RemoteCommand {
            command: "play_track_id".to_string(),
            value: Some(serde_json::json!(entry.track_id.clone())),
        })
        .style(move |_, status| {
            let pressed = matches!(status, button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if is_current {
                    c(if glass { g.accent_soft } else { t.hover })
                } else if pressed {
                    c(if glass { g.row_hover } else { t.hover })
                } else {
                    c(Rgba::rgba(0, 0, 0, 0.0))
                })),
                text_color: c(t.text),
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            }
        });
        list = list.push(btn);
    }
    let header = row![
        row![
            icon(icons::LIST_MUSIC, 15.0, c(if glass { g.accent } else { t.border_bright })),
            text(if glass { "PC Up Next" } else { "[ PC QUEUE ]" })
                .size(if glass { 13.5 } else { 11.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright })),
            status_badge(app, count_text(queue.len(), "track", "tracks"), BadgeTone::Muted),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
        space().width(Fill),
        if !queue.is_empty() {
            action_button(
                app,
                "remote-queue-clear",
                None,
                if glass { "Clear" } else { "[ CLEAR ]" },
                mode_variant(glass, false, false),
                Length::Shrink,
                true,
                Some(Message::RemoteCommand {
                    command: "clear_queue".to_string(),
                    value: None,
                }),
            )
        } else {
            Element::from(space().width(0))
        },
    ]
    .align_y(Alignment::Center)
    .width(Fill);
    let body = column![header, mscroll(list, t, mode).height(Fill).width(Fill)]
        .spacing(8)
        .width(Fill)
        .height(Fill);
    let _ = t_anim;
    panel_surface(
        app,
        body.into(),
        iced::Padding {
            top: 12.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        },
        if glass { 22.0 } else { 0.0 },
        true,
    )
}

fn queue_panel(app: &App, t_anim: f32) -> Element<'_, Message> {
    if app.is_remote_target() {
        return remote_queue_panel(app, t_anim);
    }
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let screen_w_seed = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let text_w = (screen_w_seed - 44.0 - 2.0 * 14.0 - 2.0 * 12.0 - 40.0 - 12.0 - 36.0).max(80.0);
    let mut list = column![].spacing(4).width(Fill);
    if app.queue.is_empty() {
        list = list.push(
            text(if glass {
                "Queue is empty. Play a track or add tracks from the library."
            } else {
                "> queue empty"
            })
            .size(if glass { 12.5 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
        );
    }
    let mono = !glass;
    for entry in app.queue.iter().take(80) {
        let Some(track) = app.tracks.iter().find(|track| track.id == entry.track_id) else {
            continue;
        };
        let is_current = app.current_entry_id.as_deref() == Some(entry.entry_id.as_str());
        let title = fit_text(&display_title(track), text_w, 13.0, mono);
        let author = fit_text(&track.author, text_w, 10.5, mono);
        let row_inner = row![
            art_tile(app, Some(&track.id), 36.0, 9.0),
            column![
                text(title)
                    .size(if glass { 13.0 } else { 12.0 })
                    .font(ui_weight(mode, iced::font::Weight::Semibold))
                    .color(c(if is_current {
                        if glass { g.accent } else { t.border_bright }
                    } else if glass {
                        g.text_bright
                    } else {
                        t.text_bright
                    }))
                    .wrapping(Wrapping::None),
                text(author)
                    .size(if glass { 10.5 } else { 10.0 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted }))
                    .wrapping(Wrapping::None),
            ]
            .spacing(1)
            .width(Fill),
            if is_current {
                equalizer_bars(app, 13.0, 2.2, 1.8)
            } else {
                Element::from(space().width(0))
            },
            icon_button(
                app,
                &format!("queue-remove-{}", entry.entry_id),
                icons::X,
                13.0,
                32.0,
                mode_variant(glass, false, false),
                true,
                false,
                Some(Message::QueueRemove(entry.entry_id.clone())),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill);
        let row_id = format!("queue-row-{}", entry.entry_id);
        let lp_active = app.mobile_long_press_active.as_deref() == Some(row_id.as_str());
        let lp_armed = lp_active && app.mobile_long_press_armed;
        let btn = button(container(row_inner).padding(iced::Padding {
            top: 4.0,
            right: 4.0,
            bottom: 4.0,
            left: 4.0,
        }))
        .padding(0)
        .width(Fill)
        .on_press(tap(row_id.clone(), Message::PlayQueueEntry(entry.entry_id.clone())))
        .style(move |_, status| {
            let pressed = matches!(status, button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if lp_active {
                    c(if glass {
                        if lp_armed { g.accent_soft.mix(g.row_hover, 0.35) } else { g.accent_soft }
                    } else {
                        t.hover
                    })
                } else if is_current {
                    c(if glass { g.accent_soft } else { t.hover })
                } else if pressed {
                    c(if glass { g.row_hover } else { t.hover })
                } else {
                    c(Rgba::rgba(0, 0, 0, 0.0))
                })),
                text_color: c(t.text),
                border: Border {
                    color: c(if lp_active {
                        if glass { g.accent } else { t.border_bright }
                    } else {
                        Rgba::rgba(0, 0, 0, 0.0)
                    }),
                    width: if lp_active { 1.0 } else { 0.0 },
                    radius: if glass { 10.0.into() } else { 0.0.into() },
                },
                shadow: if lp_active && glass {
                    Shadow {
                        color: c(g.accent_glow.with_alpha(if lp_armed { 0.8 } else { 0.35 })),
                        offset: Vector::new(0.0, 1.0),
                        blur_radius: if lp_armed { 16.0 } else { 8.0 },
                    }
                } else {
                    Shadow::default()
                },
                snap: true,
            }
        });
        let btn = long_press_wrap(
            btn,
            app,
            row_id,
            Message::MobileOpenTrackMenu {
                track_id: track.id.clone(),
                source: ContextSource::Queue,
                playlist_id: entry.playlist_id.clone(),
                queue_entry_id: Some(entry.entry_id.clone()),
            },
        );
        list = list.push(btn);
    }
    let header = row![
        row![
            icon(icons::LIST_MUSIC, 15.0, c(if glass { g.accent } else { t.border_bright })),
            text(if glass { "Up Next" } else { "[ UP NEXT ]" })
                .size(if glass { 13.5 } else { 11.5 })
                .font(ui_weight(mode, iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright })),
            status_badge(app, count_text(app.queue.len(), "track", "tracks"), BadgeTone::Muted),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
        space().width(Fill),
        if !app.queue.is_empty() {
            action_button(
                app,
                "queue-clear",
                None,
                if glass { "Clear" } else { "[ CLEAR ]" },
                mode_variant(glass, false, false),
                Length::Shrink,
                true,
                Some(Message::QueueClear),
            )
        } else {
            Element::from(space().width(0))
        },
    ]
    .align_y(Alignment::Center)
    .width(Fill);
    let body = column![
        header,
        mscroll(list, t, mode).height(Fill).width(Fill),
    ]
    .spacing(8)
    .width(Fill)
    .height(Fill);
    let _ = t_anim;
    panel_surface(
        app,
        body.into(),
        iced::Padding {
            top: 12.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        },
        if glass { 22.0 } else { 0.0 },
        true,
    )
}

fn lyric_sweep_chunks(text: &str, max_units: f32) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut units = 0.0_f32;
    let max_units = max_units.max(4.0);
    for ch in text.chars() {
        let u = if ch.is_ascii() { 1.0 } else { 1.9 };
        if units + u > max_units && !current.is_empty() {
            if let Some(pos) = current.rfind(' ') {
                if pos > 0 {
                    let rest = current[pos + 1..].to_string();
                    current.truncate(pos);
                    chunks.push(std::mem::take(&mut current));
                    current = rest;
                    units = current.chars().map(|c| if c.is_ascii() { 1.0 } else { 1.9 }).sum();
                } else {
                    chunks.push(std::mem::take(&mut current));
                    units = 0.0;
                }
            } else {
                chunks.push(std::mem::take(&mut current));
                units = 0.0;
            }
        }
        current.push(ch);
        units += u;
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    if chunks.is_empty() {
        chunks.push(text.to_string());
    }
    chunks
}

fn swept_lyric_text<'a>(
    value: &'a str,
    size: f32,
    base: Rgba,
    lit: Rgba,
    progress: f32,
    font: iced::Font,
    glass: bool,
    max_width: f32,
) -> Element<'a, Message> {
    let total_units: f32 = value
        .chars()
        .map(|ch| if ch.is_ascii() { 1.0 } else { 1.9 })
        .sum::<f32>()
        .max(1.0);
    let front = progress.clamp(0.0, 1.0) * total_units;
    let char_factor = if glass { 0.55 } else { 0.62 };
    let max_units = (max_width / (size * char_factor)).max(6.0);
    let chunks = lyric_sweep_chunks(value, max_units);
    let feather = if glass { 2.2_f32 } else { 0.0_f32 };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let mut cumulative = 0.0_f32;
    for chunk in chunks {
        let mut cells: Vec<Element<'a, Message>> = Vec::new();
        for ch in chunk.chars() {
            let u = if ch.is_ascii() { 1.0 } else { 1.9 };
            let mid = cumulative + u * 0.5;
            let mix = if glass {
                ((front - mid) / (2.0 * feather) + 0.5).clamp(0.0, 1.0)
            } else if front >= cumulative + u * 0.35 {
                1.0
            } else {
                0.0
            };
            cumulative += u;
            let color = base.mix(lit, mix);
            if ch == ' ' {
                cells.push(
                    container(space())
                        .width(Length::Fixed(size * 0.30))
                        .height(Length::Fixed(size * 1.05))
                        .into(),
                );
            } else {
                cells.push(
                    text(ch.to_string())
                        .size(size)
                        .font(font)
                        .color(c(color))
                        .into(),
                );
            }
        }
        rows.push(
            container(row(cells).spacing(0).align_y(Alignment::Center))
                .width(Fill)
                .center_x(Fill)
                .into(),
        );
    }
    column(rows)
        .spacing(0)
        .align_x(Alignment::Center)
        .width(Fill)
        .into()
}

struct LyricViewLine<'a> {
    time: f64,
    end_time: f64,
    text: &'a str,
    romanized: Option<&'a str>,
}

fn lyrics_lines_element<'a>(
    app: &'a App,
    lines: &[LyricViewLine<'a>],
    position: f64,
    remote: bool,
    scroll_id: &'static str,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let animations = app.settings.animations_enabled;
    let screen_w = app.window_size.width.max(360.0) - app.safe_insets.left - app.safe_insets.right;
    let sweep_w = (screen_w - 44.0 - 24.0 - 20.0 - 12.0).max(170.0);
    let active = lines
        .iter()
        .rposition(|line| position + 0.04 >= line.time)
        .map(|index| index as i32)
        .unwrap_or(-1);
    let track_id = if remote {
        app.remote_client
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.track.as_ref())
            .map(|track| track.id.clone())
            .unwrap_or_default()
    } else {
        app.current
            .as_ref()
            .map(|track| track.id.clone())
            .unwrap_or_default()
    };
    let mut lines_col = column![].spacing(0).width(Fill);
    for (index, line) in lines.iter().enumerate() {
        let is_active = index as i32 == active;
        let sung = index as i32 <= active;
        let line_start = line.time;
        let line_span = (line.end_time - line.time).max(0.35);
        let progress = if is_active {
            ((position - line_start) / line_span).clamp(0.0, 1.0) as f32
        } else if sung {
            1.0
        } else {
            0.0
        };
        let entry = if is_active {
            ((position - line_start) / 0.42).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let bounce = if animations && is_active {
            (std::f32::consts::PI * entry).sin().max(0.0)
        } else {
            0.0
        };
        let lift = 3.2 * bounce;
        let font_size = if is_active {
            if glass { 17.0 + 1.0 * bounce } else { 15.5 + 0.8 * bounce }
        } else if glass {
            15.0
        } else {
            13.5
        };
        let base_font = ui_weight(
            mode,
            if is_active {
                iced::font::Weight::Semibold
            } else {
                iced::font::Weight::Normal
            },
        );
        let line_text = if line.text.trim().is_empty() {
            "♪"
        } else {
            line.text
        };
        let base_color = if is_active {
            if glass {
                g.text_muted.mix(g.text, 0.35)
            } else {
                t.text_muted
            }
        } else if sung {
            if glass { g.text } else { t.text }
        } else if glass {
            g.text_muted.with_alpha(0.72)
        } else {
            t.text_muted
        };
        let lit_color = if glass { g.accent } else { t.border_bright };
        let mut line_col = column![].spacing(2).width(Fill).align_x(Alignment::Center);
        if is_active || sung {
            line_col = line_col.push(crate::ui::lyrics_view::mobile_swept_line(
                line_text,
                font_size,
                base_font,
                base_color,
                lit_color,
                progress,
                &track_id,
                index,
                false,
                glass,
                sweep_w,
                animations,
            ));
        } else {
            let inactive_line: Element<'_, Message> = text(line_text.to_string())
                .size(font_size)
                .font(base_font)
                .color(c(base_color))
                .align_x(Alignment::Center)
                .wrapping(Wrapping::Word)
                .width(Fill)
                .into();
            line_col = line_col.push(inactive_line);
        }
        if let Some(romanized) = line.romanized {
            if !romanized.trim().is_empty() && romanized.trim() != line_text.trim() {
                let rom_size = if is_active {
                    if glass { 12.0 + 0.5 * bounce } else { 11.0 + 0.4 * bounce }
                } else if glass {
                    11.2
                } else {
                    10.2
                };
                let rom_font = ui_regular(mode);
                if is_active || sung {
                    line_col = line_col.push(crate::ui::lyrics_view::mobile_swept_line(
                        romanized,
                        rom_size,
                        rom_font,
                        if is_active {
                            if glass { g.text_muted.with_alpha(0.85) } else { t.text_muted }
                        } else if glass {
                            g.text_muted.with_alpha(0.85)
                        } else {
                            t.text_muted
                        },
                        if glass {
                            t.accent_secondary
                        } else {
                            t.border_bright.with_alpha(0.75)
                        },
                        progress,
                        &track_id,
                        index,
                        true,
                        glass,
                        sweep_w,
                        animations,
                    ));
                } else {
                    let rom_el: Element<'_, Message> = text(romanized.to_string())
                        .size(rom_size)
                        .font(rom_font)
                        .color(c(if glass { g.text_muted.with_alpha(0.75) } else { t.text_dim }))
                        .align_x(Alignment::Center)
                        .wrapping(Wrapping::Word)
                        .width(Fill)
                        .into();
                    line_col = line_col.push(rom_el);
                }
            }
        }
        let inner = container(line_col)
            .padding(iced::Padding {
                top: 8.0 - lift,
                right: 10.0,
                bottom: 8.0 + lift,
                left: 10.0,
            })
            .width(Fill)
            .style(move |_| {
                if is_active {
                    if glass {
                        container::Style {
                            background: Some(Background::Color(c(g.accent_soft.with_alpha(0.58)))),
                            border: Border {
                                color: c(g.accent.with_alpha(0.36)),
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            shadow: Shadow {
                                color: c(g.accent_glow.with_alpha(0.30)),
                                offset: Vector::new(0.0, 2.0),
                                blur_radius: 14.0,
                            },
                            ..Default::default()
                        }
                    } else {
                        container::Style {
                            background: Some(Background::Color(c(t.hover))),
                            border: Border {
                                color: c(t.border_bright),
                                width: 1.0,
                                radius: 0.0.into(),
                            },
                            ..Default::default()
                        }
                    }
                } else {
                    container::Style::default()
                }
            });
        let line_id = format!("lyric-{index}");
        let message = if remote {
            Message::RemoteSeekTo(line.time)
        } else {
            Message::SeekTo(line.time)
        };
        let line_btn = button(inner)
            .padding(0)
            .width(Fill)
            .on_press(tap(line_id, message))
            .style(move |_, status| {
                let pressed = matches!(status, button::Status::Pressed);
                button::Style {
                    background: if pressed {
                        Some(Background::Color(c(if glass {
                            g.row_hover.with_alpha(0.30)
                        } else {
                            t.hover.with_alpha(0.35)
                        })))
                    } else {
                        None
                    },
                    text_color: Color::WHITE,
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                }
            });
        lines_col = lines_col.push(line_btn);
    }
    mscroll(lines_col, t, mode)
        .id(iced::widget::Id::new(scroll_id))
        .height(Fill)
        .width(Fill)
        .on_scroll(move |viewport| Message::MobileLyricsScrolled {
            remote,
            y: viewport.absolute_offset().y,
            viewport_h: viewport.bounds().height,
            content_h: viewport.content_bounds().height,
        })
        .into()
}

fn lyrics_panel(app: &App, t_anim: f32) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let _ = t_anim;
    let romanized_mode = app.settings.lyrics_display_mode == "romanized";
    let romaji_label = if glass {
        if romanized_mode { "Original" } else { "Romaji" }
    } else if romanized_mode {
        "[ ORIGINAL ]"
    } else {
        "[ ROMAJI ]"
    };
    let romaji_btn = action_button(
        app,
        "lyrics-romaji-toggle",
        Some(icons::GLOBE),
        romaji_label,
        mode_variant(glass, romanized_mode, false),
        Length::Shrink,
        true,
        Some(Message::SetLyricsMode(if romanized_mode {
            "original".to_string()
        } else {
            "romanized".to_string()
        })),
    );
    let mut header_right: Element<'_, Message> = space().width(0).into();
    if let Some(result) = &app.lyrics.result {
        header_right = text(fit_text(&result.source, 90.0, 10.0, true))
            .size(10.0)
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .into();
    }
    let header = row![
        icon(icons::AUDIO_LINES, 15.0, c(if glass { g.accent } else { t.border_bright })),
        text(if glass { "Lyrics" } else { "[ LYRICS ]" })
            .size(if glass { 13.5 } else { 11.5 })
            .font(ui_weight(mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text_bright } else { t.text_bright })),
        space().width(Fill),
        header_right,
        romaji_btn,
    ]
    .spacing(7)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut content = column![header].spacing(8).width(Fill).height(Fill);
    if app.lyrics.loading {
        content = content.push(
            row![
                activity_dots(app, 16.0),
                text(if glass {
                    "Searching LRCLIB & fallback lyrics..."
                } else {
                    "> searching lrclib..."
                })
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else if let Some(error) = &app.lyrics.error {
        content = content.push(
            text(error.clone())
                .size(if glass { 12.0 } else { 11.0 })
                .font(ui_regular(mode))
                .color(c(t.danger))
                .wrapping(Wrapping::Word),
        );
        content = content.push(action_button(
            app,
            "lyrics-retry",
            Some(icons::REFRESH_CW),
            if glass { "Retry lyrics" } else { "[ RETRY ]" },
            mode_variant(glass, false, false),
            Length::Shrink,
            true,
            Some(Message::LyricsRetry),
        ));
    } else if let Some(parsed) = &app.lyrics.parsed {
        let romanized = if romanized_mode {
            app.lyrics.romanized.as_ref()
        } else {
            None
        };
        let view_lines: Vec<LyricViewLine<'_>> = parsed
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| LyricViewLine {
                time: line.time,
                end_time: line.end_time,
                text: line.text.as_str(),
                romanized: romanized
                    .and_then(|rom| rom.lines.get(index))
                    .map(String::as_str),
            })
            .collect();
        content = content.push(lyrics_lines_element(
            app,
            &view_lines,
            app.playback.position.max(0.0),
            false,
            "mobile-lyrics-scroll",
        ));
        if romanized_mode && app.lyrics.romanized.as_ref().is_some_and(|r| r.incomplete_japanese) {
            content = content.push(
                text(if glass {
                    "Partial romaji: some kanji readings could not be resolved offline."
                } else {
                    "> partial romaji: unresolved kanji remain"
                })
                .size(if glass { 10.0 } else { 9.5 })
                .font(ui_regular(mode))
                .color(c(if glass { g.text_muted } else { t.text_muted }))
                .wrapping(Wrapping::Word),
            );
        }
        content = content.push(
            text(if glass {
                "Tap a line to seek · drag to scroll without seeking"
            } else {
                "> tap line: seek / drag: scroll"
            })
            .size(if glass { 10.5 } else { 9.5 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        );
    } else if !app.lyrics.raw.trim().is_empty() {
        content = content.push(
            mscroll(
                text(app.lyrics.raw.clone())
                    .size(if glass { 14.0 } else { 12.5 })
                    .font(ui_regular(mode))
                    .color(c(if glass { g.text } else { t.text }))
                    .align_x(Alignment::Center)
                    .wrapping(Wrapping::Word)
                    .width(Fill),
                t,
                mode,
            )
            .height(Length::Fixed(240.0))
            .width(Fill),
        );
    } else {
        content = content.push(
            text(if glass {
                "No lyrics loaded yet. Tap retry to fetch synced lyrics."
            } else {
                "> no lyrics loaded"
            })
            .size(if glass { 12.0 } else { 11.0 })
            .font(ui_regular(mode))
            .color(c(if glass { g.text_muted } else { t.text_muted }))
            .wrapping(Wrapping::Word),
        );
        content = content.push(action_button(
            app,
            "lyrics-retry",
            Some(icons::REFRESH_CW),
            if glass { "Fetch lyrics" } else { "[ FETCH ]" },
            mode_variant(glass, false, false),
            Length::Shrink,
            true,
            Some(Message::LyricsRetry),
        ));
    }

    panel_surface(
        app,
        content.into(),
        iced::Padding {
            top: 12.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        },
        if glass { 22.0 } else { 0.0 },
        true,
    )
}
