use iced::widget::{button, column, container, row, scrollable, space, stack};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, ContextSource, Message};
use crate::theme::UiMode;
use crate::ui::common::{btn_style, ButtonKind, c, panel_style, scroll_style, txt, ui_regular, ui_weight};

pub fn overlay(app: &App) -> Option<Element<'_, Message>> {
    if !app.queue_drawer_open { return None; }
    let t = app.tokens; let mode = app.settings.ui_mode; let glass = mode == UiMode::Glass; let g = t.glass;
    let bright = if glass { g.text_bright } else { t.text_bright }; let muted = if glass { g.text_muted } else { t.text_muted };
    let header = row![
        column![txt("Up Next", 16.0, bright, ui_weight(mode, iced::font::Weight::Bold)), txt(format!("{} queued · current first", app.queue.len()), 11.0, muted, ui_regular(mode))].spacing(2).width(Fill),
        button(txt(if glass {"Clear"} else {"[ CLEAR ]"}, 11.0, muted, ui_regular(mode))).padding([5,9]).on_press(Message::QueueClear).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s)),
        button(txt(if glass {"Close"} else {"[ X ]"}, 11.0, muted, ui_regular(mode))).padding([5,9]).on_press(Message::CloseQueueDrawer).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s)),
    ].spacing(8).align_y(Alignment::Center).width(Fill);
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    for (idx, entry) in app.queue.iter().enumerate() {
        let track = app.tracks.iter().find(|x| x.id == entry.track_id);
        let title = track.map(|x| x.title.clone()).unwrap_or_else(|| format!("Missing track ({})", entry.track_id));
        let author = track.map(|x| x.author.clone()).unwrap_or_default();
        let cur = app.current_entry_id.as_deref() == Some(entry.entry_id.as_str());
        let color = if cur { if glass { g.accent } else { t.border_bright } } else { bright };
        let up = button(txt("↑", 13.0, muted, ui_regular(mode))).padding([3,6]).on_press_maybe(if idx==0 {None} else {Some(Message::QueueMove{entry_id:entry.entry_id.clone(),direction:-1})}).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s));
        let down = button(txt("↓", 13.0, muted, ui_regular(mode))).padding([3,6]).on_press_maybe(if idx+1>=app.queue.len() {None} else {Some(Message::QueueMove{entry_id:entry.entry_id.clone(),direction:1})}).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s));
        let rm = button(txt("×", 13.0, crate::theme::hex("#fca5a5"), ui_regular(mode))).padding([3,6]).on_press(Message::QueueRemove(entry.entry_id.clone())).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s));
        let play = button(column![container(txt(title,12.0,color,ui_weight(mode,iced::font::Weight::Semibold))).width(Length::Fixed(170.0)).clip(true),container(txt(author,10.0,muted,ui_regular(mode))).width(Length::Fixed(170.0)).clip(true)].spacing(1).align_x(Alignment::Start)).padding([4,4]).on_press(Message::PlayQueueEntry(entry.entry_id.clone())).style(move |_,_| button::Style { background: Some(Background::Color(c(if cur { g.accent_soft } else { if glass { g.row } else { t.panel } }))), text_color: c(color), border: Border { color: c(if cur { if glass {g.accent} else {t.border_bright} } else if glass {g.border} else {t.border}), width: 1.0, radius: if glass {10.0.into()} else {0.0.into()} }, shadow: Shadow::default(), snap: true });
        let pw = iced::widget::mouse_area(play).on_right_press(Message::OpenContextMenu{track_id:entry.track_id.clone(),source:ContextSource::Queue,playlist_id:None});
        rows.push(container(row![pw,up,down,rm].spacing(4).align_y(Alignment::Center).width(Fill)).width(Fill).padding([3,0]).into());
    }
    if rows.is_empty() { rows.push(txt("Queue is empty.", 12.0, muted, ui_regular(mode))); }
    let list = scrollable(column(rows).spacing(4).width(Fill)).height(Fill).width(Fill).style(scroll_style(t,mode));
    let sleep = row![
        txt(format!("Sleep timer: {}", app.sleep_timer_label()), 11.0, muted, ui_regular(mode)), space().width(Fill),
        button(txt(if glass {"Cycle Timer"} else {"[ SLEEP TIMER ]"},11.0,if glass {g.text} else {t.text_bright},ui_regular(mode))).padding([5,9]).on_press(Message::CycleSleepTimer).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s)),
        button(txt(if glass {"Shortcuts ?"} else {"[ ? ]"},11.0,muted,ui_regular(mode))).padding([5,9]).on_press(Message::ToggleShortcuts).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s)),
    ].spacing(8).align_y(Alignment::Center).width(Fill);
    let panel = container(column![header,list,container(sleep).padding(iced::Padding{top:10.0,right:0.0,bottom:0.0,left:0.0})].width(Fill).height(Fill)).width(Length::Fixed(430.0)).height(Fill).padding(14.0)
        .style(move |_| { if glass { let mut s=panel_style(t,mode,false); s.background=Some(Background::Color(c(g.surface_solid))); s.border=Border{color:c(g.border_strong),width:1.0,radius:20.0.into()}; s } else { panel_style(t,mode,false) } });
    let backdrop = button(space()).width(Fill).height(Fill).on_press(Message::CloseQueueDrawer).style(|_,_| button::Style{background:Some(Background::Color(Color::from_rgba8(0,0,0,0.45))),text_color:Color::TRANSPARENT,border:Border::default(),shadow:Shadow::default(),snap:true});
    let layer = container(row![space().width(Fill),panel].width(Fill).height(Fill).padding(iced::Padding{top:12.0,right:12.0,bottom:100.0,left:0.0})).width(Fill).height(Fill);
    Some(stack(vec![backdrop.into(),layer.into()]).into())
}
