use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = "1.7.0";
pub const PREVIOUS_APP_VERSION: &str = "1.5.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    #[default]
    Glass,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeId {
    #[default]
    Green,
    Cool,
    Amber,
    Crimson,
    Violet,
    Paper,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub id: ThemeId,
    pub name: &'static str,
    pub description: &'static str,
    pub background: &'static str,
    pub accent: &'static str,
    pub font_size: u32,
    pub swatches: [&'static str; 4],
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Green,
        ThemeId::Cool,
        ThemeId::Amber,
        ThemeId::Crimson,
        ThemeId::Violet,
        ThemeId::Paper,
    ];

    pub fn preset(self) -> ThemePreset {
        match self {
            ThemeId::Green => ThemePreset {
                id: self,
                name: "Green Phosphor",
                description: "Classic monochrome terminal with neon phosphor green.",
                background: "#0a0e0a",
                accent: "#22c55e",
                font_size: 16,
                swatches: ["#0a0e0a", "#111812", "#234428", "#22c55e"],
            },
            ThemeId::Cool => ThemePreset {
                id: self,
                name: "Cool Monospace",
                description: "Frost cyan and ice blue on deep developer slate.",
                background: "#0d1117",
                accent: "#38bdf8",
                font_size: 16,
                swatches: ["#0d1117", "#161b22", "#30363d", "#38bdf8"],
            },
            ThemeId::Amber => ThemePreset {
                id: self,
                name: "Amber CRT",
                description: "Warm amber phosphor for late-night terminal sessions.",
                background: "#120d08",
                accent: "#f59e0b",
                font_size: 16,
                swatches: ["#120d08", "#1c150d", "#4a3415", "#f59e0b"],
            },
            ThemeId::Crimson => ThemePreset {
                id: self,
                name: "Crimson Night",
                description: "High-contrast red terminal with a dark industrial mood.",
                background: "#100809",
                accent: "#ef4444",
                font_size: 16,
                swatches: ["#100809", "#1b0e10", "#4c1d24", "#ef4444"],
            },
            ThemeId::Violet => ThemePreset {
                id: self,
                name: "Ultraviolet",
                description: "Violet accents over a deep purple-black workspace.",
                background: "#0c0914",
                accent: "#a78bfa",
                font_size: 16,
                swatches: ["#0c0914", "#151022", "#3b2d63", "#a78bfa"],
            },
            ThemeId::Paper => ThemePreset {
                id: self,
                name: "Paper Mono",
                description: "A light, high-contrast paper theme for bright rooms.",
                background: "#f5f2e8",
                accent: "#0f766e",
                font_size: 16,
                swatches: ["#f5f2e8", "#fffdf7", "#c9c2ad", "#0f766e"],
            },
        }
    }

    pub fn name(self) -> &'static str {
        self.preset().name
    }

    pub fn from_name(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "cool" | "light" => ThemeId::Cool,
            "amber" => ThemeId::Amber,
            "crimson" => ThemeId::Crimson,
            "violet" => ThemeId::Violet,
            "paper" => ThemeId::Paper,
            _ => ThemeId::Green,
        }
    }
}

impl UiMode {
    pub fn normalize(value: &str) -> Self {
        if value.eq_ignore_ascii_case("terminal") {
            UiMode::Terminal
        } else {
            UiMode::Glass
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, alpha: f32) -> Self {
        Self { a: alpha, ..self }
    }

    pub fn mix(self, other: Self, amount: f32) -> Self {
        let ratio = amount.clamp(0.0, 1.0);
        Self {
            r: (self.r as f32 + (other.r as f32 - self.r as f32) * ratio).round() as u8,
            g: (self.g as f32 + (other.g as f32 - self.g as f32) * ratio).round() as u8,
            b: (self.b as f32 + (other.b as f32 - self.b as f32) * ratio).round() as u8,
            a: self.a,
        }
    }

    pub fn into_color(self) -> iced::Color {
        iced::Color::from_rgba8(self.r, self.g, self.b, self.a.clamp(0.0, 1.0))
    }
}

pub fn hex_to_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let trimmed = value.trim().trim_start_matches('#');
    let hex = if trimmed.len() == 3 {
        trimmed.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        trimmed.to_string()
    };
    if hex.len() != 6 {
        return None;
    }
    let parsed = u32::from_str_radix(&hex, 16).ok()?;
    Some((
        ((parsed >> 16) & 0xff) as u8,
        ((parsed >> 8) & 0xff) as u8,
        (parsed & 0xff) as u8,
    ))
}

pub fn rgba_hex(value: &str, alpha: f32) -> Rgba {
    hex(value).with_alpha(alpha)
}

pub fn hex(value: &str) -> Rgba {
    let (r, g, b) = hex_to_rgb(value).unwrap_or((0, 0, 0));
    Rgba::rgb(r, g, b)
}

pub fn mix_hex(from: &str, to: &str, amount: f32) -> String {
    let a = hex(from);
    let b = hex(to);
    let ratio = amount.clamp(0.0, 1.0);
    format!(
        "#{:02x}{:02x}{:02x}",
        (a.r as f32 + (b.r as f32 - a.r as f32) * ratio).round() as u8,
        (a.g as f32 + (b.g as f32 - a.g as f32) * ratio).round() as u8,
        (a.b as f32 + (b.b as f32 - a.b as f32) * ratio).round() as u8
    )
}

fn relative_luminance(value: &str) -> f64 {
    let Some((r, g, b)) = hex_to_rgb(value) else {
        return 0.0;
    };
    let channel = |v: u8| {
        let n = v as f64 / 255.0;
        if n <= 0.03928 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

pub fn is_dark(value: &str) -> bool {
    relative_luminance(value) < 0.45
}

pub fn readable_text_color(background: &str) -> &'static str {
    let lum = relative_luminance(background);
    let black_contrast = (lum + 0.05) / 0.05;
    let white_contrast = 1.05 / (lum + 0.05);
    if black_contrast >= white_contrast {
        "#000000"
    } else {
        "#ffffff"
    }
}

pub fn is_hex_color(value: &str) -> bool {
    let v = value.trim();
    (v.len() == 4 || v.len() == 7)
        && v.starts_with('#')
        && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Copy)]
pub struct GlassTokens {
    pub surface: Rgba,
    pub surface_strong: Rgba,
    pub surface_solid: Rgba,
    pub input: Rgba,
    pub row: Rgba,
    pub row_hover: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub highlight: Rgba,
    pub shadow: Rgba,
    pub text: Rgba,
    pub text_bright: Rgba,
    pub text_muted: Rgba,
    pub text_dim: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub accent_glow: Rgba,
    pub accent_contrast: Rgba,
    pub aurora_1: Rgba,
    pub aurora_2: Rgba,
    pub aurora_3: Rgba,
    pub scrim: Rgba,
    pub modal: Rgba,
    pub modal_border: Rgba,
}

/// Exact runtime token computation from `ThemeInjector.tsx` for a background
/// and accent pair (theme presets or custom player palette).
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub bg: Rgba,
    pub panel: Rgba,
    pub input: Rgba,
    pub hover: Rgba,
    pub border: Rgba,
    pub border_bright: Rgba,
    pub text: Rgba,
    pub text_bright: Rgba,
    pub text_muted: Rgba,
    pub text_dim: Rgba,
    pub invert_bg: Rgba,
    pub invert_text: Rgba,
    pub accent: Rgba,
    pub tag_bg: Rgba,
    pub danger: Rgba,
    pub selection_bg: Rgba,
    pub selection_text: Rgba,
    pub glass: GlassTokens,
    pub dark: bool,
    pub font_size: u32,
}

impl Tokens {
    pub fn from_palette(background: &str, accent: &str, font_size: u32) -> Self {
        let background = if is_hex_color(background) {
            background.trim()
        } else {
            "#0a0e0a"
        };
        let accent = if is_hex_color(accent) {
            accent.trim()
        } else {
            "#22c55e"
        };
        let dark = is_dark(background);
        let text_hex = if dark { "#f1f5f9" } else { "#111827" };
        let accent_text_hex = readable_text_color(accent);
        let panel_hex = mix_hex(background, text_hex, 0.065);
        let input_hex = if dark {
            mix_hex(background, "#000000", 0.34)
        } else {
            mix_hex(background, "#ffffff", 0.62)
        };
        let hover_hex = mix_hex(background, accent, 0.13);
        let border_hex = mix_hex(background, accent, 0.24);
        let aurora_a_hex = mix_hex(accent, if dark { "#7c3aed" } else { "#0ea5e9" }, 0.55);
        let aurora_b_hex = mix_hex(accent, if dark { "#22d3ee" } else { "#f59e0b" }, 0.4);
        let text_bright_hex = if dark { "#ffffff" } else { "#000000" };
        let glass_base_hex = if dark {
            mix_hex(background, "#ffffff", 0.08)
        } else {
            mix_hex(background, "#ffffff", 0.72)
        };
        let glass_elevated_hex = if dark {
            mix_hex(background, "#ffffff", 0.13)
        } else {
            mix_hex(background, "#ffffff", 0.88)
        };
        let glass_input_hex = if dark {
            mix_hex(background, "#000000", 0.18)
        } else {
            mix_hex(background, "#ffffff", 0.55)
        };
        let glass_border = if dark {
            Rgba::rgba(255, 255, 255, 0.14)
        } else {
            Rgba::rgba(15, 23, 42, 0.12)
        };
        let glass_border_strong = if dark {
            Rgba::rgba(255, 255, 255, 0.26)
        } else {
            Rgba::rgba(15, 23, 42, 0.20)
        };
        let glass_highlight = if dark {
            Rgba::rgba(255, 255, 255, 0.22)
        } else {
            Rgba::rgba(255, 255, 255, 0.70)
        };
        let glass_text_hex = if dark { "#f4f7fb" } else { "#111827" };
        let glass_muted_hex = if dark {
            mix_hex(glass_text_hex, &glass_base_hex, 0.32)
        } else {
            mix_hex(glass_text_hex, &glass_base_hex, 0.38)
        };
        let accent_rgba = hex(accent);
        let glass_base = hex(&glass_base_hex);
        let glass_elevated = hex(&glass_elevated_hex);
        let glass_input = hex(&glass_input_hex);
        let muted_hex = mix_hex(text_hex, background, 0.34);
        let dim_hex = mix_hex(text_hex, background, 0.52);
        let text = hex(text_hex);
        let bg = hex(background);
        let invert_text = hex(accent_text_hex);

        Self {
            bg,
            panel: hex(&panel_hex),
            input: hex(&input_hex),
            hover: hex(&hover_hex),
            border: hex(&border_hex),
            border_bright: accent_rgba,
            text,
            text_bright: hex(text_bright_hex),
            text_muted: hex(&muted_hex),
            text_dim: hex(&dim_hex),
            invert_bg: accent_rgba,
            invert_text,
            accent: accent_rgba,
            tag_bg: hex(&mix_hex(background, accent, 0.14)),
            danger: hex("#ef4444"),
            selection_bg: accent_rgba,
            selection_text: invert_text,
            dark,
            font_size: font_size.clamp(12, 20),
            glass: GlassTokens {
                surface: glass_base.with_alpha(if dark { 0.58 } else { 0.62 }),
                surface_strong: glass_elevated.with_alpha(if dark { 0.72 } else { 0.78 }),
                surface_solid: glass_elevated,
                input: glass_input.with_alpha(if dark { 0.55 } else { 0.50 }),
                row: glass_base.with_alpha(if dark { 0.36 } else { 0.40 }),
                row_hover: glass_elevated.with_alpha(if dark { 0.52 } else { 0.60 }),
                border: glass_border,
                border_strong: glass_border_strong,
                highlight: glass_highlight,
                shadow: if dark {
                    Rgba::rgba(0, 0, 0, 0.45)
                } else {
                    Rgba::rgba(15, 23, 42, 0.14)
                },
                text: hex(glass_text_hex),
                text_bright: hex(text_bright_hex),
                text_muted: hex(&glass_muted_hex),
                text_dim: hex(&muted_hex),
                accent: accent_rgba,
                accent_soft: accent_rgba.with_alpha(if dark { 0.20 } else { 0.16 }),
                accent_glow: accent_rgba.with_alpha(if dark { 0.38 } else { 0.28 }),
                accent_contrast: invert_text,
                aurora_1: accent_rgba.with_alpha(if dark { 0.28 } else { 0.22 }),
                aurora_2: hex(&aurora_a_hex).with_alpha(if dark { 0.22 } else { 0.16 }),
                aurora_3: hex(&aurora_b_hex).with_alpha(if dark { 0.14 } else { 0.10 }),
                scrim: if dark {
                    Rgba::rgba(3, 7, 18, 0.40)
                } else {
                    Rgba::rgba(15, 23, 42, 0.24)
                },
                modal: glass_elevated.with_alpha(if dark { 0.94 } else { 0.96 }),
                modal_border: if dark {
                    Rgba::rgba(255, 255, 255, 0.18)
                } else {
                    Rgba::rgba(15, 23, 42, 0.14)
                },
            },
        }
    }

    /// Converts the Glass token set to crisp opaque matte surfaces with zero
    /// blur/glow alpha for the `Glass Effects` OFF state.
    pub fn solid_glass(mut self) -> Self {
        let base = self.glass.surface_solid;
        let panel_mix = self.bg.mix(self.text, if self.dark { 0.085 } else { 0.03 });
        let row_mix = self.bg.mix(self.text, if self.dark { 0.11 } else { 0.04 });
        let row_hover = self.bg.mix(self.text, if self.dark { 0.17 } else { 0.06 });
        let input = self.input;
        self.glass.surface = panel_mix;
        self.glass.surface_strong = panel_mix;
        self.glass.surface_solid = base.mix(panel_mix, 0.35);
        self.glass.input = input;
        self.glass.row = row_mix;
        self.glass.row_hover = row_hover;
        self.glass.highlight = Rgba::rgba(255, 255, 255, 0.04);
        self.glass.shadow = Rgba::rgba(0, 0, 0, if self.dark { 0.35 } else { 0.12 });
        self.glass.text = self.text;
        self.glass.text_bright = self.text_bright;
        self.glass.text_muted = self.text_muted;
        self.glass.text_dim = self.text_dim;
        self.glass.accent_soft = panel_mix.mix(self.accent, 0.18);
        self.glass.accent_glow = self.accent.with_alpha(0.0);
        self.glass.aurora_1 = self.bg.with_alpha(0.0);
        self.glass.aurora_2 = self.bg.with_alpha(0.0);
        self.glass.aurora_3 = self.bg.with_alpha(0.0);
        self.glass.modal = self.glass.surface_solid;
        self.glass.scrim = Rgba::rgba(0, 0, 0, 0.72);
        self.glass.modal_border = self.glass.border_strong;
        self
    }

    pub fn from_theme(theme: ThemeId, background: Option<&str>, accent: Option<&str>, font_size: u32) -> Self {
        let preset = theme.preset();
        Self::from_palette(
            background.unwrap_or(preset.background),
            accent.unwrap_or(preset.accent),
            font_size,
        )
    }
}

impl Tokens {
    /// Tailwind rem scale: the real app sets `html { font-size: fontSize px }`.
    pub fn s(&self, rem: f32) -> f32 {
        rem * self.font_size as f32
    }

    /// `text-xs` (0.75rem) scaled with the root font-size.
    pub fn xs(&self) -> f32 {
        self.s(0.75)
    }

    pub fn sm(&self) -> f32 {
        self.s(0.875)
    }

    pub fn base(&self) -> f32 {
        self.s(1.0)
    }

    pub fn lg(&self) -> f32 {
        self.s(1.125)
    }

    pub fn xl(&self) -> f32 {
        self.s(1.25)
    }

    pub fn xxl(&self) -> f32 {
        self.s(1.5)
    }
}

pub fn rgba_to_color(c: Rgba) -> iced::Color {
    c.into_color()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cool_monospace_runtime_tokens_match_v160_injector() {
        let t = Tokens::from_theme(ThemeId::Cool, None, None, 16);
        assert_eq!((t.bg.r, t.bg.g, t.bg.b), (13, 17, 23));
        assert_eq!((t.accent.r, t.accent.g, t.accent.b), (56, 189, 248));
        assert_eq!((t.text.r, t.text.g, t.text.b), (241, 245, 249));
        assert!((t.glass.surface.a - 0.58).abs() < 0.001);
        // readableTextColor picks black for bright cyan (#38bdf8)
        assert_eq!((t.invert_text.r, t.invert_text.g, t.invert_text.b), (0, 0, 0));
    }

    #[test]
    fn paper_theme_flips_to_light_tokens() {
        let t = Tokens::from_theme(ThemeId::Paper, None, None, 16);
        assert!(!t.dark);
        assert_eq!((t.text.r, t.text.g, t.text.b), (17, 24, 39));
        assert!((t.glass.surface.a - 0.62).abs() < 0.001);
    }

    #[test]
    fn all_six_theme_presets_exist() {
        assert_eq!(ThemeId::ALL.len(), 6);
        for id in ThemeId::ALL {
            assert!(!id.name().is_empty());
            assert!(is_hex_color(id.preset().background));
            assert!(is_hex_color(id.preset().accent));
        }
    }
}

/// Builds a pre-blurred glass backdrop from an image file. Called only when the
/// active track changes, never per frame.
pub fn blurred_cover(path: &std::path::Path, tint: iced::Color) -> Option<iced::widget::image::Handle> {
    let image = image::open(path).ok()?;
    let small = image.thumbnail(64, 64).to_rgba8();
    let (w, h) = small.dimensions();
    let mut rgba = small.into_raw();
    let [tr, tg, tb, _] = tint.into_rgba8();
    let tint_amount = 0.42f32;
    for px in rgba.chunks_exact_mut(4) {
        px[0] = (px[0] as f32 * (1.0 - tint_amount) + tr as f32 * tint_amount) as u8;
        px[1] = (px[1] as f32 * (1.0 - tint_amount) + tg as f32 * tint_amount) as u8;
        px[2] = (px[2] as f32 * (1.0 - tint_amount) + tb as f32 * tint_amount) as u8;
        px[3] = 255;
    }
    let blurred = image::imageops::blur(&image::RgbaImage::from_raw(w, h, rgba)?, 6.0);
    let big = image::imageops::resize(&blurred, 320, 320, image::imageops::FilterType::Triangle);
    let (bw, bh) = big.dimensions();
    Some(iced::widget::image::Handle::from_rgba(
        bw,
        bh,
        big.into_raw(),
    ))
}

/// Builds a cached, pre-blurred Liquid Glass backdrop from the active
/// aurora/cover aura once when a floating overlay opens. Never called per frame.
pub fn modal_glass_backdrop(
    tokens: &Tokens,
    cover: Option<&iced::widget::image::Handle>,
) -> iced::widget::image::Handle {
    let w = 320u32;
    let h = 200u32;
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let bg = tokens.bg;
    let cool_a = if tokens.dark { Rgba::rgba(20, 86, 96, 1.0) } else { tokens.glass.aurora_1 };
    let cool_b = if tokens.dark { Rgba::rgba(28, 112, 124, 1.0) } else { tokens.glass.aurora_2 };
    let layers = [
        (0.18f32, 0.12f32, 0.62f32, 0.58f32, cool_a, 0.72f32),
        (0.84f32, 0.18f32, 0.58f32, 0.54f32, cool_b, 0.68f32),
        (0.52f32, 1.02f32, 0.74f32, 0.60f32, tokens.glass.aurora_3, 0.78f32),
    ];
    let cover_rgba: Option<(u32, u32, &[u8])> = match cover {
        Some(iced::widget::image::Handle::Rgba { width, height, pixels, .. }) => {
            let expected = (*width as usize) * (*height as usize) * 4;
            (pixels.len() == expected).then_some((*width, *height, pixels.as_ref()))
        }
        _ => None,
    };
    let tint = if tokens.dark { [10.0f32, 31.0, 36.0] } else { [bg.r as f32, bg.g as f32, bg.b as f32] };
    for y in 0..h {
        for x in 0..w {
            let fx = (x as f32 + 0.5) / w as f32;
            let fy = (y as f32 + 0.5) / h as f32;
            let mut rgb = if tokens.dark {
                [
                    bg.r as f32 * 0.55 + tint[0] * 0.45,
                    bg.g as f32 * 0.55 + tint[1] * 0.45,
                    bg.b as f32 * 0.55 + tint[2] * 0.45,
                ]
            } else {
                [bg.r as f32, bg.g as f32, bg.b as f32]
            };
            for (cx, cy, rx, ry, color, stop) in layers {
                let dx = (fx - cx) / rx;
                let dy = (fy - cy) / ry;
                let dist = (dx * dx + dy * dy).sqrt();
                let t = (1.0 - dist / stop).clamp(0.0, 1.0);
                let a = t * color.a;
                if a > 0.0 {
                    rgb[0] = rgb[0] * (1.0 - a) + color.r as f32 * a;
                    rgb[1] = rgb[1] * (1.0 - a) + color.g as f32 * a;
                    rgb[2] = rgb[2] * (1.0 - a) + color.b as f32 * a;
                }
            }
            if let Some((cw, ch, data)) = cover_rgba {
                let cw_f = cw as f32;
                let ch_f = ch as f32;
                let scale = (w as f32 / cw_f).max(h as f32 / ch_f);
                let crop_w = w as f32 / scale;
                let crop_h = h as f32 / scale;
                let ox = (cw_f - crop_w) * 0.5 + fx * crop_w;
                let oy = (ch_f - crop_h) * 0.5 + fy * crop_h;
                let sx = (ox.floor() as i64).clamp(0, cw as i64 - 1) as usize;
                let sy = (oy.floor() as i64).clamp(0, ch as i64 - 1) as usize;
                let idx = (sy * cw as usize + sx) * 4;
                if idx + 3 < data.len() {
                    let blend = 0.58f32;
                    rgb[0] = rgb[0] * (1.0 - blend) + data[idx] as f32 * blend;
                    rgb[1] = rgb[1] * (1.0 - blend) + data[idx + 1] as f32 * blend;
                    rgb[2] = rgb[2] * (1.0 - blend) + data[idx + 2] as f32 * blend;
                }
            }
            // Liquid Glass cool tint overlay.
            let cool_mix = if tokens.dark { 0.20f32 } else { 0.08f32 };
            let cool = if tokens.dark { [12.0f32, 36.0, 42.0] } else { [bg.r as f32, bg.g as f32, bg.b as f32] };
            rgb[0] = rgb[0] * (1.0 - cool_mix) + cool[0] * cool_mix;
            rgb[1] = rgb[1] * (1.0 - cool_mix) + cool[1] * cool_mix;
            rgb[2] = rgb[2] * (1.0 - cool_mix) + cool[2] * cool_mix;
            let idx = ((y * w + x) * 4) as usize;
            pixels[idx] = rgb[0].round().clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = rgb[1].round().clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = rgb[2].round().clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }
    let blurred = image::imageops::blur(
        &image::RgbaImage::from_raw(w, h, pixels).unwrap_or_else(|| image::RgbaImage::new(w, h)),
        2.4,
    );
    iced::widget::image::Handle::from_rgba(w, h, blurred.into_raw())
}

/// Renders the exact v1.6.0 `.app-root` Glass aurora radial-gradient backdrop
/// (three translucent radial gradients over `--term-bg`) once per token change.
pub fn aurora_backdrop(tokens: &Tokens) -> iced::widget::image::Handle {
    let w = 480u32;
    let h = 320u32;
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let bg = tokens.bg;
    let layers = [
        (0.16f32, 0.10f32, 0.60f32, 0.55f32, tokens.glass.aurora_1, 0.64f32),
        (0.86f32, 0.18f32, 0.56f32, 0.52f32, tokens.glass.aurora_2, 0.66f32),
        (0.54f32, 1.02f32, 0.72f32, 0.58f32, tokens.glass.aurora_3, 0.72f32),
    ];
    for y in 0..h {
        for x in 0..w {
            let fx = (x as f32 + 0.5) / w as f32;
            let fy = (y as f32 + 0.5) / h as f32;
            let mut rgb = [bg.r as f32, bg.g as f32, bg.b as f32];
            for (cx, cy, rx, ry, color, stop) in layers {
                let dx = (fx - cx) / rx;
                let dy = (fy - cy) / ry;
                let dist = (dx * dx + dy * dy).sqrt();
                let t = (1.0 - dist / stop).clamp(0.0, 1.0);
                let a = t * color.a;
                if a > 0.0 {
                    rgb[0] = rgb[0] * (1.0 - a) + color.r as f32 * a;
                    rgb[1] = rgb[1] * (1.0 - a) + color.g as f32 * a;
                    rgb[2] = rgb[2] * (1.0 - a) + color.b as f32 * a;
                }
            }
            let idx = ((y * w + x) * 4) as usize;
            pixels[idx] = rgb[0].round().clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = rgb[1].round().clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = rgb[2].round().clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }
    iced::widget::image::Handle::from_rgba(w, h, pixels)
}
