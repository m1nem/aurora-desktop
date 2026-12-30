use iced::widget::{button, container, mouse_area, row, space};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};

use crate::icons;
use crate::state::{App, Message};
use crate::theme::{Tokens, UiMode};
use crate::ui::common::{
    c, icon, logo_mark, regular, sans, sans_weight, ui_regular, weight,
};
use crate::ui::widgets::{anim_button, anim_icon_button, AnimButtonKind};

const MINI_MINIMIZE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#ffffff" stroke-width="1.25" stroke-linecap="round"><path d="M2.5 6h7"/></svg>"##;
const MINI_MAXIMIZE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linejoin="round"><rect x="2.5" y="2.5" width="7" height="7" rx="1.1"/></svg>"##;
const MINI_RESTORE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#ffffff" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3.8" width="6.2" height="6.2" rx="1"/><path d="M3.8 3.8V2.7a.7.7 0 0 1 .7-.7h4.8a.7.7 0 0 1 .7.7v4.8a.7.7 0 0 1-.7.7H8.2"/></svg>"##;
const MINI_CLOSE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#ffffff" stroke-width="1.25" stroke-linecap="round"><path d="M3 3l6 6M9 3l-6 6"/></svg>"##;

/// Tracks both the selected title-bar mode and the decoration state we last
/// applied to the OS window, so repeated clicks are strictly idempotent even
/// though iced 0.14 only exposes `toggle_decorations`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleBarState {
    pub custom_title_bar: bool,
    pub os_decorations: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleBarAction {
    None,
    ToggleDecorations,
}

impl TitleBarState {
    /// Creates startup state for the persisted mode. The OS window is created
    /// with native decorations enabled, so `initial_os_decorations` is true on
    /// desktop platforms.
    pub fn launch(mode: &str, initial_os_decorations: bool) -> Self {
        Self {
            custom_title_bar: mode != "native",
            os_decorations: initial_os_decorations,
        }
    }

    pub fn desired_os_decorations(&self) -> bool {
        !self.custom_title_bar
    }

    pub fn needs_os_toggle(&self) -> bool {
        self.os_decorations != self.desired_os_decorations()
    }

    pub fn set_desired_mode(&mut self, mode: &str) {
        self.custom_title_bar = mode != "native";
    }

    /// Selects a mode and returns whether the OS decoration state must be
    /// toggled once. Never returns a toggle when the applied OS state already
    /// matches the requested mode.
    pub fn select(&mut self, mode: &str, window_available: bool) -> TitleBarAction {
        self.set_desired_mode(mode);
        if window_available && self.needs_os_toggle() {
            self.os_decorations = self.desired_os_decorations();
            TitleBarAction::ToggleDecorations
        } else {
            TitleBarAction::None
        }
    }
}

#[cfg(test)]
mod titlebar_state_tests {
    use super::*;

    #[test]
    fn launch_custom_syncs_once_then_clicks_are_noops() {
        let mut state = TitleBarState::launch("custom", true);
        assert!(state.custom_title_bar);
        // Startup sync removes native decorations exactly once.
        assert_eq!(state.select("custom", true), TitleBarAction::ToggleDecorations);
        assert!(!state.os_decorations);
        // Clicking Custom again must never re-enable native decorations.
        assert_eq!(state.select("custom", true), TitleBarAction::None);
        assert_eq!(state.select("custom", true), TitleBarAction::None);
        assert!(!state.os_decorations);
        // Clicking Native once enables native decorations.
        assert_eq!(state.select("native", true), TitleBarAction::ToggleDecorations);
        assert!(!state.custom_title_bar);
        assert!(state.os_decorations);
        // Clicking Native a second time must never hide them.
        assert_eq!(state.select("native", true), TitleBarAction::None);
        assert!(state.os_decorations);
        // Switching back to Custom yields custom-only again.
        assert_eq!(state.select("custom", true), TitleBarAction::ToggleDecorations);
        assert!(!state.os_decorations);
        assert!(state.custom_title_bar);
    }

    #[test]
    fn launch_native_needs_no_toggle_and_repeats_stay_native() {
        let mut state = TitleBarState::launch("native", true);
        assert!(!state.custom_title_bar);
        assert_eq!(state.select("native", true), TitleBarAction::None);
        assert!(state.os_decorations);
        assert_eq!(state.select("native", true), TitleBarAction::None);
        assert!(state.os_decorations);
    }

    #[test]
    fn startup_before_window_is_available_defers_toggle() {
        let mut state = TitleBarState::launch("custom", true);
        assert_eq!(state.select("custom", false), TitleBarAction::None);
        assert!(state.os_decorations, "must not fake applied state before window exists");
        assert_eq!(state.select("custom", true), TitleBarAction::ToggleDecorations);
        assert!(!state.os_decorations);
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let height = 36.0_f32;
    let accent_rgba = if glass {
        t.glass.accent
    } else {
        t.border_bright
    };
    let accent = c(accent_rgba);
    let text_main = if glass {
        t.glass.text
    } else {
        t.text
    };
    let text_muted = if glass {
        t.glass.text_muted
    } else {
        t.text_muted
    };
    let dim = if glass {
        t.glass.text_muted
    } else {
        t.text_dim
    };

    let left_padding = if glass { t.s(1.25) } else { t.s(1.0) };
    let route = if app.full_mode_open {
        "now playing".to_string()
    } else {
        app.route.label()
    };
    let brand_font = if glass {
        sans_weight(iced::font::Weight::Semibold)
    } else {
        regular()
    };
    let drag_content = row![
        logo_mark(t, 16.0, accent_rgba),
        iced::widget::text("aurora")
            .size(t.xs())
            .font(brand_font)
            .color(accent),
        iced::widget::text("/")
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(dim)),
        iced::widget::text(route)
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(text_muted)),
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center);

    let drag_region = mouse_area(
        container(drag_content)
            .padding(iced::Padding {
                top: 0.0,
                right: t.s(1.0),
                bottom: 0.0,
                left: left_padding,
            })
            .width(Fill)
            .height(Fill)
            .align_y(Alignment::Center),
    )
    .on_press(Message::WindowDrag)
    .on_double_click(Message::WindowToggleMaximize);

    let kofi = anim_button(
        app,
        "titlebar-kofi",
        AnimButtonKind::Pill,
        false,
        true,
        iced::Padding {
            top: 6.0,
            right: if glass { 11.0 } else { t.s(0.5) },
            bottom: 6.0,
            left: if glass { 11.0 } else { t.s(0.5) },
        },
        Length::Shrink,
        Length::Fixed(24.0),
        999.0,
        Some(Message::OpenExternal("https://ko-fi.com/m1nem".to_string())),
        move |look| {
            let fg = if glass {
                look.fg.mix(t.glass.accent, 0.65)
            } else {
                look.fg
            };
            row![
                icon(icons::COFFEE, 12.0, c(fg)),
                iced::widget::text("Ko-fi")
                    .size(if glass { 11.0 } else { 10.0 })
                    .font(if glass {
                        sans_weight(iced::font::Weight::Semibold)
                    } else {
                        weight(iced::font::Weight::Semibold)
                    })
                    .color(c(fg)),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        },
    );

    let controls = row![
        kofi,
        space().width(t.s(0.375)),
        anim_icon_button(
            app,
            "titlebar-minimize",
            MINI_MINIMIZE,
            10.0,
            24.0,
            AnimButtonKind::Ghost,
            false,
            true,
            Some(Message::WindowMinimize),
        ),
        anim_icon_button(
            app,
            "titlebar-maximize",
            if app.maximized { MINI_RESTORE } else { MINI_MAXIMIZE },
            10.0,
            24.0,
            AnimButtonKind::Ghost,
            false,
            true,
            Some(Message::WindowToggleMaximize),
        ),
        anim_icon_button(
            app,
            "titlebar-close",
            MINI_CLOSE,
            10.0,
            24.0,
            AnimButtonKind::Danger,
            false,
            true,
            Some(Message::WindowClose),
        ),
    ]
    .spacing(t.s(0.375))
    .padding(iced::Padding {
        top: 0.0,
        right: t.s(0.625),
        bottom: 0.0,
        left: 0.0,
    })
    .height(Fill)
    .align_y(Alignment::Center);

    let bg = if glass {
        None
    } else {
        Some(Background::Color(c(t.panel)))
    };
    let border_color = if glass {
        Color::TRANSPARENT
    } else {
        c(t.border)
    };

    let bar = container(row![container(drag_region).width(Fill).height(Fill), controls].height(Fill).width(Fill).align_y(Alignment::Center))
        .width(Fill)
        .height(Length::Fixed(height))
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: if glass { 4.0 } else { 0.0 },
        })
        .style(move |_| container::Style {
            text_color: Some(c(text_main)),
            background: bg,
            border: Border {
                color: border_color,
                width: if glass { 0.0 } else { 1.0 },
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        });

    bar.into()
}
