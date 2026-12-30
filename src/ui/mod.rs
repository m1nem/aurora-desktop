#[cfg(target_os = "android")]
pub mod mobile;
pub mod common;
pub mod context_menu;
pub mod download_queue;
pub mod full_mode;
#[cfg(windows)]
pub mod glass_backdrop;
pub mod modals;
pub mod player_dock;
pub mod queue_drawer;
pub mod resize;
pub mod lyrics_view;
pub mod sidebar;
pub mod toast;
pub mod titlebar;
pub mod views;
pub mod widgets;
pub mod visualizer;

#[cfg(not(windows))]
use iced::widget::image;
use iced::widget::{column, container, scrollable, space, stack};
#[cfg(not(windows))]
use iced::ContentFit;
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};

use crate::state::{App, Message};
use crate::theme::UiMode;
use common::{c, scroll_style};

pub fn view(app: &App) -> Element<'_, Message> {
    #[cfg(target_os = "android")]
    {
        return mobile::view(app);
    }
    #[cfg(not(target_os = "android"))]
    {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;

    // Windows full mode paints an opaque overlay above the main interface;
    // skip building and rendering the hidden route UI behind it so software
    // rasterizers do not pay for those pixels every frame.
    #[cfg(windows)]
    if app.full_mode_open {
        let base: Element<'_, Message> = container(space())
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.bg))),
                ..Default::default()
            })
            .into();
        return modals::overlay(app, base);
    }

    let mut layers: Vec<Element<'_, Message>> = Vec::new();
    layers.push(
        iced::widget::mouse_area(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(t.bg))),
                    ..Default::default()
                }),
        )
        .on_press(Message::FocusWindow)
        .into(),
    );
    // Keep the decorative layer slots invariant so cover loads, Glass
    // Effects toggles, and mode switches never remount the main view (and
    // therefore never reset scroll position).
    if glass && app.settings.glass_effects {
        // Full-window texture sampling is extremely slow on Windows software
        // rasterizers, so Windows draws the same aurora backdrop and cover
        // tint procedurally in a fragment shader instead of image layers.
        #[cfg(windows)]
        {
            layers.push(glass_backdrop::shader_backdrop(
                glass_backdrop::main_backdrop_params(t, app.cover.as_ref()),
            ));
            layers.push(
                container(space())
                    .width(Fill)
                    .height(Fill)
                    .into(),
            );
        }
        #[cfg(not(windows))]
        {
            layers.push(
                image(app.aurora_backdrop.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Cover)
                    .into(),
            );
            if let Some(cover) = &app.cover {
                layers.push(
                    image(cover.clone())
                        .width(Fill)
                        .height(Fill)
                        .content_fit(ContentFit::Cover)
                        .opacity(0.16_f32)
                        .into(),
                );
            } else {
                layers.push(container(space()).width(Fill).height(Fill).into());
            }
        }
    } else {
        layers.push(container(space()).width(Fill).height(Fill).into());
        layers.push(container(space()).width(Fill).height(Fill).into());
    }

    let route_progress = crate::state::ease_out_cubic(app.route_anim_progress());
    let route_slide = if app.settings.animations_enabled && app.settings.ui_mode == UiMode::Glass {
        (1.0 - route_progress) * 6.0
    } else { 0.0 };
    let page: Element<'_, Message> = if app.full_mode_open { space().width(Fill).into() } else { container(views::view(app))
        .width(Fill)
        .padding(iced::Padding {
            top: if glass { t.s(1.1) } else { t.s(1.5) } + route_slide,
            right: if glass { t.s(1.25) } else { t.s(1.5) },
            bottom: if glass { t.s(1.0) } else { t.s(1.5) },
            left: if glass { t.s(1.0) } else { t.s(1.5) },
        })
        .into() };
    let main = scrollable(page)
        .id(iced::widget::Id::new("aurora-main-scroll"))
        .height(Fill)
        .width(Fill)
        .style(scroll_style(t, mode));

    let show_custom_bar = app.settings.title_bar_mode == "custom";
    let titlebar: Element<'_, Message> = if show_custom_bar {
        titlebar::view(app)
    } else {
        space().height(0).into()
    };

    let sidebar = sidebar::view(app);
    let dock = player_dock::view(app);

    let content: Element<'_, Message> = if glass {
        column![
            titlebar,
            iced::widget::row![
                sidebar,
                column![container(main).height(Fill).width(Fill), dock]
                    .height(Fill)
                    .width(Fill)
            ]
            .height(Fill)
            .width(Fill)
        ]
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        column![
            titlebar,
            iced::widget::row![sidebar, container(main).height(Fill).width(Fill)]
                .height(Fill)
                .width(Fill),
            dock
        ]
        .width(Fill)
        .height(Fill)
        .into()
    };

    layers.push(content);
    layers.push(resize::overlay(app));
    let root = container(stack(layers))
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(t.bg))),
            text_color: Some(c(t.text)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        })
        .into();
    modals::overlay(app, root)
    }
}

#[allow(dead_code)]
fn _lengths(_: Length, _: Alignment) {}
