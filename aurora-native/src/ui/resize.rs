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

pub const EDGE: f32 = 6.0;
pub const CORNER: f32 = 10.0;

/// Pure geometry for a resize strip in window-local logical pixels
/// `(x, y, width, height)`.
pub fn strip_rect(direction: Direction, width: f32, height: f32) -> (f32, f32, f32, f32) {
    match direction {
        Direction::North => (0.0, 0.0, width, EDGE.min(height)),
        Direction::South => (0.0, (height - EDGE).max(0.0), width, EDGE.min(height)),
        Direction::West => (0.0, 0.0, EDGE.min(width), height),
        Direction::East => ((width - EDGE).max(0.0), 0.0, EDGE.min(width), height),
        Direction::NorthWest => (0.0, 0.0, CORNER.min(width), CORNER.min(height)),
        Direction::NorthEast => ((width - CORNER).max(0.0), 0.0, CORNER.min(width), CORNER.min(height)),
        Direction::SouthWest => (0.0, (height - CORNER).max(0.0), CORNER.min(width), CORNER.min(height)),
        Direction::SouthEast => ((width - CORNER).max(0.0), (height - CORNER).max(0.0), CORNER.min(width), CORNER.min(height)),
    }
}

pub fn overlay(app: &App) -> Element<'_, Message> {
    if app.maximized || app.full_mode_open {
        return space().width(Fill).height(Fill).into();
    }
    let edge = EDGE;
    let corner = CORNER;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_strips_stay_on_outer_perimeter_and_clear_titlebar_controls() {
        let (w, h) = (1280.0_f32, 860.0_f32);
        let dirs = [
            Direction::North,
            Direction::South,
            Direction::East,
            Direction::West,
            Direction::NorthEast,
            Direction::NorthWest,
            Direction::SouthEast,
            Direction::SouthWest,
        ];
        // Center of the window and titlebar drag body below the north strip are clear.
        let interior = [(w / 2.0, h / 2.0), (w / 2.0, 20.0), (300.0, 30.0)];
        for direction in dirs {
            let (x, y, sw, sh) = strip_rect(direction, w, h);
            for (px, py) in interior {
                let inside = px >= x && px <= x + sw && py >= y && py <= y + sh;
                assert!(!inside, "{direction:?} strip must not cover ({px}, {py})");
            }
            if matches!(direction, Direction::NorthEast | Direction::East) {
                // Window controls end at least 11px from the right edge; strips must
                // stay outside the clickable close button rectangle.
                assert!(x >= w - 10.0, "controls strip overlaps close button on {direction:?}");
            }
        }
        // North strip only covers the top 6px so titlebar dragging works below it.
        assert_eq!(strip_rect(Direction::North, w, h).3, EDGE);
        assert_eq!(strip_rect(Direction::East, w, h).2, EDGE);
    }
}
