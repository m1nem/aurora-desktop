use iced::widget::{button, column, container, row, space, stack};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, ContextSource, Message};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{c, frosted_surface, txt, ui_regular};
use crate::ui::widgets::{anim_button, AnimButtonKind};

pub fn overlay(app: &App) -> Option<Element<'_, Message>> {
    let menu = app.context_menu.as_ref()?;
    let t = app.tokens; let mode = app.settings.ui_mode; let glass = mode == UiMode::Glass; let g = t.glass;
    let track_id = menu.track_id.clone();
    let liked = app.is_track_liked(&track_id);
    let in_playlist = menu.source == ContextSource::Playlist && menu.playlist_id.is_some();
    let has_file = app.tracks.iter().find(|x| x.id == track_id).and_then(|x| x.file_path.as_ref()).is_some();
    let danger_color = if glass {
        t.danger.mix(g.text, 0.30)
    } else {
        t.danger.mix(t.text_bright, 0.25)
    };
    let item = |label: String, msg: Message, danger: bool| -> Element<'_, Message> {
        let id = format!("context-{}-{}", if danger { "danger" } else { "item" }, label);
        anim_button(
            app,
            &id,
            if danger { AnimButtonKind::Danger } else { AnimButtonKind::Ghost },
            false,
            true,
            if glass {
                iced::Padding { top: 7.0, right: 10.0, bottom: 7.0, left: 10.0 }
            } else {
                iced::Padding { top: 5.0, right: 9.0, bottom: 5.0, left: 9.0 }
            },
            Fill,
            Length::Shrink,
            if glass { 8.0 } else { 0.0 },
            Some(msg),
            move |look| txt(label.clone(), 12.0, look.fg, ui_regular(mode)),
        )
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
    let panel = container(frosted_surface(
        app,
        column(rows).spacing(2).width(Fill).into(),
        12.0,
        iced::Padding::from(if glass { 8 } else { 4 }),
    ))
    .width(Length::Fixed(236.0));
    let backdrop = button(space()).width(Fill).height(Fill).on_press(Message::CloseContextMenu).style(|_, _| button::Style { background: None, text_color: Color::TRANSPARENT, border: Border::default(), shadow: Shadow::default(), snap: true });
    let open_t = if app.settings.animations_enabled && app.anim_targets.contains_key("desktop:context") {
        crate::state::ease_out_cubic(app.anim_value("desktop:context").clamp(0.0, 1.0))
    } else {
        1.0
    };
    let layer = container(container(panel).width(Fill).height(Fill).padding(iced::Padding {
        top: menu.y + (1.0 - open_t) * 8.0,
        right: 0.0,
        bottom: 0.0,
        left: menu.x,
    })).width(Fill).height(Fill);
    Some(stack(vec![backdrop.into(), layer.into()]).into())
}
