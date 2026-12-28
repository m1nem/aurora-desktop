use iced::widget::{button, column, container, row, space};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{c, icon, regular, txt, ui_regular};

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
    for toast in &app.toasts {
        let dismiss_id = toast.id;
        let message_color = if glass { g.text } else { t.text_bright };
        let content: Element<'_, Message> = if glass {
            let sparkle: Element<'_, Message> = container(icon(icons::SPARKLES, 14.0, c(g.accent)))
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
            let dismiss_el: Element<'_, Message> = button(icon(icons::X, 12.0, c(g.text_muted)))
                    .width(24)
                    .height(24)
                    .padding(0)
                    .on_press(Message::DismissToast(dismiss_id))
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: if hovered {
                                Some(Background::Color(c(g.row_hover)))
                            } else {
                                None
                            },
                            text_color: c(if hovered { g.text } else { g.text_muted }),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        }
                    })
                    .into();
            row![sparkle, msg_el, dismiss_el]
                .spacing(10)
                .align_y(Alignment::Start)
                .width(Fill)
                .into()
        } else {
            let label_el: Element<'_, Message> = txt("[ AURORA ]", 11.0, t.border_bright, regular());
            let msg_el: Element<'_, Message> = container(txt(
                toast.message.clone(),
                11.0,
                message_color,
                regular(),
            ))
            .width(Fill)
            .into();
            let dismiss_el: Element<'_, Message> = button(txt("x", 10.0, t.text_dim, regular()))
                    .padding([0, 4])
                    .on_press(Message::DismissToast(dismiss_id))
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: None,
                            text_color: c(if hovered { t.text_bright } else { t.text_dim }),
                            border: Border {
                                color: c(if hovered { t.border_bright } else { t.border }),
                                width: 1.0,
                                radius: 0.0.into(),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        }
                    })
                    .into();
            row![label_el, msg_el, dismiss_el]
                .spacing(8)
                .align_y(Alignment::Start)
                .width(Fill)
                .into()
        };

        let toast_box = container(content)
            .width(Fill)
            .padding(if glass { 14.0 } else { 12.0 })
            .style(move |_| {
                if glass {
                    container::Style {
                        text_color: Some(c(g.text)),
                        background: Some(Background::Color(c(g.surface_strong))),
                        border: Border {
                            color: c(g.border_strong),
                            width: 1.0,
                            radius: 16.0.into(),
                        },
                        shadow: Shadow {
                            color: c(g.shadow),
                            offset: Vector::new(0.0, 14.0),
                            blur_radius: 36.0,
                        },
                        snap: true,
                    }
                } else {
                    container::Style {
                        text_color: Some(c(t.text_bright)),
                        background: Some(Background::Color(c(t.panel))),
                        border: Border {
                            color: c(t.border_bright),
                            width: 1.0,
                            radius: 0.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                }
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
