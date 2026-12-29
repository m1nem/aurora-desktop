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
