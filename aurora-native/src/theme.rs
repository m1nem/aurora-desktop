use std::path::Path;

use iced::{Background, Border, Color, Shadow, Vector, widget::image::Handle};
use serde::{Deserialize, Serialize};

use crate::backend::models::preferences::UserPreferences;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    #[default]
    Glass,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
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

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Green,
        ThemeId::Cool,
        ThemeId::Amber,
        ThemeId::Crimson,
        ThemeId::Violet,
        ThemeId::Paper,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Green => "Green Phosphor",
            ThemeId::Cool => "Cool Monospace",
            ThemeId::Amber => "Amber CRT",
            ThemeId::Crimson => "Crimson Night",
            ThemeId::Violet => "Ultraviolet",
            ThemeId::Paper => "Paper Mono",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "cool" | "light" => ThemeId::Cool,
            "amber" => ThemeId::Amber,
            "crimson" => ThemeId::Crimson,
            "violet" => ThemeId::Violet,
            "paper" => ThemeId::Paper,
            _ => ThemeId::Green,
        }
    }

    pub fn from_legacy(prefs: &UserPreferences) -> (ThemeId, UiMode) {
        (Self::from_name(&prefs.theme), UiMode::Glass)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub panel: Color,
    pub input: Color,
    pub hover: Color,
    pub border: Color,
    pub border_bright: Color,
    pub text: Color,
    pub text_bright: Color,
    pub muted: Color,
    pub dim: Color,
    pub accent: Color,
    pub invert_bg: Color,
    pub invert_text: Color,
    pub danger: Color,
    pub light: bool,
}

impl Palette {
    pub fn resolve(theme: ThemeId, mode: UiMode) -> Self {
        let (bg, panel, input, hover, border, accent, text, text_bright, muted, dim, danger, light) =
            match theme {
                ThemeId::Green => (
                    rgb(10, 14, 10),
                    rgb(17, 24, 18),
                    rgb(6, 9, 6),
                    rgb(24, 38, 26),
                    rgb(35, 68, 40),
                    rgb(34, 197, 94),
                    rgb(240, 253, 244),
                    rgb(255, 255, 255),
                    rgb(163, 163, 163),
                    rgb(115, 115, 115),
                    rgb(239, 68, 68),
                    false,
                ),
                ThemeId::Cool => (
                    rgb(13, 17, 23),
                    rgb(22, 27, 34),
                    rgb(10, 13, 20),
                    rgb(31, 41, 55),
                    rgb(48, 54, 61),
                    rgb(56, 189, 248),
                    rgb(226, 232, 240),
                    rgb(255, 255, 255),
                    rgb(148, 163, 184),
                    rgb(100, 116, 139),
                    rgb(248, 113, 113),
                    false,
                ),
                ThemeId::Amber => (
                    rgb(18, 13, 8),
                    rgb(28, 21, 13),
                    rgb(10, 7, 4),
                    rgb(49, 35, 16),
                    rgb(74, 52, 21),
                    rgb(245, 158, 11),
                    rgb(254, 243, 199),
                    rgb(255, 251, 235),
                    rgb(214, 190, 140),
                    rgb(146, 124, 86),
                    rgb(239, 68, 68),
                    false,
                ),
                ThemeId::Crimson => (
                    rgb(16, 8, 9),
                    rgb(27, 14, 16),
                    rgb(10, 4, 5),
                    rgb(45, 20, 24),
                    rgb(76, 29, 36),
                    rgb(239, 68, 68),
                    rgb(254, 226, 226),
                    rgb(255, 255, 255),
                    rgb(214, 160, 160),
                    rgb(148, 104, 104),
                    rgb(248, 113, 113),
                    false,
                ),
                ThemeId::Violet => (
                    rgb(12, 9, 20),
                    rgb(21, 16, 34),
                    rgb(7, 5, 12),
                    rgb(34, 26, 56),
                    rgb(59, 45, 99),
                    rgb(167, 139, 250),
                    rgb(237, 233, 254),
                    rgb(255, 255, 255),
                    rgb(168, 160, 196),
                    rgb(114, 108, 138),
                    rgb(248, 113, 113),
                    false,
                ),
                ThemeId::Paper => (
                    rgb(245, 242, 232),
                    rgb(255, 253, 247),
                    rgb(238, 234, 222),
                    rgb(228, 223, 207),
                    rgb(201, 194, 173),
                    rgb(15, 118, 110),
                    rgb(28, 25, 23),
                    rgb(12, 10, 9),
                    rgb(87, 83, 78),
                    rgb(120, 113, 108),
                    rgb(185, 28, 28),
                    true,
                ),
            };

        let _ = mode;
        Self {
            bg,
            panel,
            input,
            hover,
            border,
            border_bright: accent,
            text,
            text_bright,
            muted,
            dim,
            accent,
            invert_bg: accent,
            invert_text: if light { rgb(245, 242, 232) } else { rgb(6, 9, 6) },
            danger,
            light,
        }
    }

    pub fn alpha(&self, color: Color, opacity: f32) -> Color {
        Color { a: opacity, ..color }
    }

    pub fn card_radius(&self, mode: UiMode) -> f32 {
        match mode {
            UiMode::Glass => 16.0,
            UiMode::Terminal => 2.0,
        }
    }

    pub fn surface(&self, mode: UiMode, elevation: u8) -> Background {
        match mode {
            UiMode::Glass => {
                let alpha = match elevation {
                    0 => 0.62,
                    1 => 0.72,
                    2 => 0.84,
                    _ => 0.92,
                };
                Background::Color(self.alpha(self.panel, alpha))
            }
            UiMode::Terminal => Background::Color(self.panel),
        }
    }

    pub fn shadow(&self, mode: UiMode) -> Shadow {
        match mode {
            UiMode::Glass => Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.28),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            UiMode::Terminal => Shadow::default(),
        }
    }

    pub fn border(&self, mode: UiMode, bright: bool) -> Border {
        Border {
            color: if bright {
                self.alpha(self.border_bright, 0.75)
            } else {
                self.alpha(self.border, if self.light { 0.9 } else { 0.85 })
            },
            width: 1.0,
            radius: self.card_radius(mode).into(),
        }
    }
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

pub fn parse_hex(value: &str, fallback: Color) -> Color {
    let trimmed = value.trim().trim_start_matches('#');
    let expanded = if trimmed.len() == 3 {
        trimmed.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        trimmed.to_string()
    };
    if expanded.len() != 6 {
        return fallback;
    }
    let Ok(parsed) = u32::from_str_radix(&expanded, 16) else {
        return fallback;
    };
    Color::from_rgb8(
        ((parsed >> 16) & 0xff) as u8,
        ((parsed >> 8) & 0xff) as u8,
        (parsed & 0xff) as u8,
    )
}

/// Builds a pre-blurred glass backdrop from an image file. Called only when the
/// active track changes, never per frame.
pub fn blurred_cover(path: &Path, tint: Color) -> Option<Handle> {
    let image = image::open(path).ok()?;
    let small = image.thumbnail(64, 64).to_rgba8();
    let (w, h) = small.dimensions();
    let mut rgba = small.into_raw();
    // Premultiply-free tint blend toward the theme background so text stays
    // readable over the backdrop.
    let [tr, tg, tb, _] = tint.into_rgba8();
    let tint_amount = 0.42f32;
    for px in rgba.chunks_exact_mut(4) {
        px[0] = (px[0] as f32 * (1.0 - tint_amount) + tr as f32 * tint_amount) as u8;
        px[1] = (px[1] as f32 * (1.0 - tint_amount) + tg as f32 * tint_amount) as u8;
        px[2] = (px[2] as f32 * (1.0 - tint_amount) + tb as f32 * tint_amount) as u8;
        px[3] = 255;
    }
    let blurred = image::imageops::blur(&image::RgbaImage::from_raw(w, h, rgba)?, 6.0);
    let big = image::imageops::resize(
        &blurred,
        320,
        320,
        image::imageops::FilterType::Triangle,
    );
    let (bw, bh) = big.dimensions();
    Some(Handle::from_rgba(bw, bh, big.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_themes_resolve_and_cycle() {
        assert_eq!(ThemeId::ALL.len(), 6);
        let mut theme = ThemeId::Green;
        for _ in 0..6 {
            let palette = Palette::resolve(theme, UiMode::Terminal);
            assert!(palette.accent.a > 0.0);
            theme = theme.next();
        }
        assert_eq!(theme, ThemeId::Green);
    }

    #[test]
    fn terminal_mode_has_crisp_radius_and_opaque_surface() {
        let pal = Palette::resolve(ThemeId::Green, UiMode::Terminal);
        assert_eq!(pal.card_radius(UiMode::Terminal), 2.0);
        match pal.surface(UiMode::Terminal, 1) {
            Background::Color(color) => assert_eq!(color.a, 1.0),
            _ => panic!("expected solid color surface"),
        }
        assert_eq!(pal.card_radius(UiMode::Glass), 16.0);
    }

    #[test]
    fn parses_short_and_long_hex_colors() {
        let fallback = rgb(1, 2, 3);
        assert_eq!(parse_hex("#22c55e", fallback), rgb(34, 197, 94));
        assert_eq!(parse_hex("#fff", fallback), rgb(255, 255, 255));
        assert_eq!(parse_hex("nope", fallback), fallback);
    }
}
