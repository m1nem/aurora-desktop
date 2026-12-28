use iced::widget::{container, mouse_area, space};
use iced::{
    window::Direction, Alignment, Element, Fill, Length, Point, Rectangle,
};
use iced::mouse;

use crate::state::{App, Message};

fn strip<'a>(
    app: &'a App,
    direction: Direction,
    cursor: mouse::Interaction,
    width: Length,
    height: Length,
    align_x: Alignment,
    align_y: Alignment,
) -> Element<'a, Message> {
    let active = !app.maximized && !app.full_mode_open;
    let area = container(space())
        .width(width)
        .height(height)
        .style(move |_| container::Style {
            background: None,
            ..Default::default()
        });
    let area: Element<'a, Message> = if active {
        mouse_area(area)
            .interaction(cursor)
            .on_press(Message::ResizeWindow(direction))
            .into()
    } else {
        area.into()
    };
    let wrapper = container(area)
        .width(Fill)
        .height(Fill)
        .align_x(align_x)
        .align_y(align_y);
    wrapper.into()
}

pub fn overlay(app: &App) -> Element<'_, Message> {
    if app.maximized || app.full_mode_open {
        return space().width(Fill).height(Fill).into();
    }
    let edge = 6.0_f32;
    let corner = 12.0_f32;
    iced::widget::stack(vec![
        strip(app, Direction::North, mouse::Interaction::ResizingVertically, Fill, Length::Fixed(edge), Alignment::Center, Alignment::Start),
        strip(app, Direction::South, mouse::Interaction::ResizingVertically, Fill, Length::Fixed(edge), Alignment::Center, Alignment::End),
        strip(app, Direction::West, mouse::Interaction::ResizingHorizontally, Length::Fixed(edge), Fill, Alignment::Start, Alignment::Center),
        strip(app, Direction::East, mouse::Interaction::ResizingHorizontally, Length::Fixed(edge), Fill, Alignment::End, Alignment::Center),
        strip(app, Direction::NorthWest, mouse::Interaction::ResizingDiagonallyUp, Length::Fixed(corner), Length::Fixed(corner), Alignment::Start, Alignment::Start),
        strip(app, Direction::NorthEast, mouse::Interaction::ResizingDiagonallyUp, Length::Fixed(corner), Length::Fixed(corner), Alignment::End, Alignment::Start),
        strip(app, Direction::SouthWest, mouse::Interaction::ResizingDiagonallyDown, Length::Fixed(corner), Length::Fixed(corner), Alignment::Start, Alignment::End),
        strip(app, Direction::SouthEast, mouse::Interaction::ResizingDiagonallyDown, Length::Fixed(corner), Length::Fixed(corner), Alignment::End, Alignment::End),
    ])
    .into()
}

#[allow(dead_code)]
fn _point(_: Point, _: Rectangle) {}
