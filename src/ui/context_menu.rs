use iced::widget::{button, column, container, row, space, stack};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, ContextSource, Message};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{btn_style, ButtonKind, c, panel_style, txt, ui_regular};

pub fn overlay(app: &App) -> Option<Element<'_, Message>> {
    let menu = app.context_menu.as_ref()?;
    let t = app.tokens; let mode = app.settings.ui_mode; let glass = mode == UiMode::Glass; let g = t.glass;
    let track_id = menu.track_id.clone();
    let liked = app.is_track_liked(&track_id);
    let in_playlist = menu.source == ContextSource::Playlist && menu.playlist_id.is_some();
    let has_file = app.tracks.iter().find(|x| x.id == track_id).and_then(|x| x.file_path.as_ref()).is_some();
    let item = |label: String, msg: Message, danger: bool| -> Element<'_, Message> {
        button(txt(label, 12.0, if danger { crate::theme::hex("#fca5a5") } else if glass { g.text } else { t.text }, ui_regular(mode)))
            .width(Fill).padding(if glass { [7, 10] } else { [5, 9] }).on_press(msg)
            .style(move |_, status| { let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                if glass { button::Style { background: Some(Background::Color(c(if hovered { g.row_hover } else { Rgba::rgba(0,0,0,0.0) }))), text_color: c(if danger { crate::theme::hex("#fca5a5") } else { g.text }), border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 8.0.into() }, shadow: Shadow::default(), snap: true } }
                else { let mut s = btn_style(t, mode, ButtonKind::Ghost, status); s.background = if hovered { Some(Background::Color(c(t.hover))) } else { None }; if danger { s.text_color = c(crate::theme::hex("#fca5a5")); } s } })
            .into()
    };
    let mut rows: Vec<Element<'_, Message>> = vec![
        item(if liked { "♥  Unlike (remove from Liked)".into() } else { "♡  Like (add to Liked)".into() }, Message::ContextLike, false),
        item("▶  Play".into(), Message::ContextPlay, false),
        item("Play Next".into(), Message::ContextPlayNext, false),
        item("Add to Queue".into(), Message::ContextAddToQueue, false),
        item("Add to Playlist…".into(), Message::ContextAddToPlaylist, false),
    ];
    if in_playlist { rows.push(item("Remove from this Playlist".into(), Message::ContextRemoveFromPlaylist, true)); }
    rows.push(item("Track Details / Audio Quality".into(), Message::ContextTrackDetails, false));
    if has_file { rows.push(item("Open File Location".into(), Message::ContextOpenLocation, false)); }
    rows.push(item("Copy Title – Artist".into(), Message::ContextCopyTitleArtist, false));
    let panel = container(column(rows).spacing(2).width(Fill)).width(Length::Fixed(236.0)).padding(if glass { 8.0 } else { 4.0 })
        .style(move |_| { let mut s = panel_style(t, mode, false); if glass { s.background = Some(Background::Color(c(g.surface_solid))); s.border = Border { color: c(g.border_strong), width: 1.0, radius: 12.0.into() }; } else { s.border = Border { color: c(t.border_bright), width: 1.0, radius: 0.0.into() }; } s });
    let backdrop = button(space()).width(Fill).height(Fill).on_press(Message::CloseContextMenu).style(|_, _| button::Style { background: None, text_color: Color::TRANSPARENT, border: Border::default(), shadow: Shadow::default(), snap: true });
    let layer = container(container(panel).width(Fill).height(Fill).padding(iced::Padding { top: menu.y, right: 0.0, bottom: 0.0, left: menu.x })).width(Fill).height(Fill);
    Some(stack(vec![backdrop.into(), layer.into()]).into())
}
