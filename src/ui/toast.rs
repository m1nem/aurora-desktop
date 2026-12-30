use iced::widget::{button, column, container, row, space};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, Message};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{c, icon, regular, txt, ui_regular};
use crate::ui::widgets::{anim_icon_button, anim_pill_button, AnimButtonKind};

pub fn overlay(app: &App) -> Option<Element<'_, Message>> {
    if app.toasts.is_empty() {
        return None;
    }
    Some(view(app))
}

fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let mut items: Vec<Element<'_, Message>> = Vec::new();
    let now = std::time::Instant::now();
    for toast in &app.toasts {
        let dismiss_id = toast.id;
        let age_ms = now
            .saturating_duration_since(toast.created)
            .as_millis() as u64;
        let (offset, alpha) = crate::state::toast_presentation(age_ms, app.settings.animations_enabled);
        let alpha_color = |color: Rgba| color.with_alpha((color.a * alpha).clamp(0.0, 1.0));
        let message_color = alpha_color(if glass { g.text } else { t.text_bright });
        let content: Element<'_, Message> = if glass {
            let sparkle: Element<'_, Message> = container(icon(icons::SPARKLES, 14.0, c(alpha_color(g.accent))))
                .padding(iced::Padding { top: 2.0, right: 0.0, bottom: 0.0, left: 0.0 })
                .into();
            let msg_el: Element<'_, Message> = container(txt(
                toast.message.clone(),
                12.0,
                message_color,
                ui_regular(mode),
            ))
            .width(Fill)
            .into();
            let dismiss_el: Element<'_, Message> = anim_icon_button(
                app,
                &format!("toast-dismiss-{dismiss_id}"),
                icons::X,
                12.0,
                24.0,
                AnimButtonKind::Ghost,
                false,
                true,
                Some(Message::DismissToast(dismiss_id)),
            );
            row![sparkle, msg_el, dismiss_el]
                .spacing(10)
                .align_y(Alignment::Start)
                .width(Fill)
                .into()
        } else {
            let label_el: Element<'_, Message> = txt("[ AURORA ]", 11.0, alpha_color(t.border_bright), regular());
            let msg_el: Element<'_, Message> = container(txt(
                toast.message.clone(),
                11.0,
                message_color,
                regular(),
            ))
            .width(Fill)
            .into();
            let dismiss_el: Element<'_, Message> = anim_pill_button(
                app,
                &format!("toast-dismiss-{dismiss_id}"),
                "x",
                AnimButtonKind::Ghost,
                false,
                true,
                Some(Message::DismissToast(dismiss_id)),
            );
            row![label_el, msg_el, dismiss_el]
                .spacing(8)
                .align_y(Alignment::Start)
                .width(Fill)
                .into()
        };

        let toast_glass_bg = alpha_color(g.modal);
        let toast_glass_border = alpha_color(g.border_strong);
        let toast_glass_text = alpha_color(g.text);
        let toast_glass_shadow = g.shadow.with_alpha((g.shadow.a * alpha).clamp(0.0, 1.0));
        let toast_term_bg = alpha_color(t.panel);
        let toast_term_border = alpha_color(t.border_bright);
        let toast_term_text = alpha_color(t.text_bright);
        let toast_box = container(content)
            .width(Fill)
            .padding(if glass { 14.0 } else { 12.0 })
            .style(move |_| {
                if glass {
                    container::Style {
                        text_color: Some(c(toast_glass_text)),
                        background: Some(Background::Color(c(toast_glass_bg))),
                        border: Border {
                            color: c(toast_glass_border),
                            width: 1.0,
                            radius: 16.0.into(),
                        },
                        shadow: Shadow {
                            color: c(toast_glass_shadow),
                            offset: Vector::new(0.0, 14.0),
                            blur_radius: 36.0,
                        },
                        snap: true,
                    }
                } else {
                    container::Style {
                        text_color: Some(c(toast_term_text)),
                        background: Some(Background::Color(c(toast_term_bg))),
                        border: Border {
                            color: c(toast_term_border),
                            width: 1.0,
                            radius: 0.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                }
            });
        let toast_box = container(toast_box)
            .padding(iced::Padding {
                top: offset,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });
        items.push(toast_box.into());
    }

    let stack = column(items).spacing(8).width(Length::Fixed(320.0));
    container(
        container(stack)
            .width(Fill)
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 104.0,
                left: 12.0,
            }),
    )
    .width(Fill)
    .height(Fill)
    .align_x(Alignment::End)
    .align_y(Alignment::End)
    .into()
}
