use iced::widget::{button, column, container, image, row, scrollable, space, stack};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, ContextSource, Message};
use crate::theme::UiMode;
use crate::ui::common::{btn_style, ButtonKind, c, frosted_panel_style, glass_snapshot_layer, icon, panel_style, scroll_style, txt, ui_regular, ui_weight};
use crate::icons;

pub fn overlay(app: &App) -> Option<Element<'_, Message>> {
    let open_value = if app.settings.animations_enabled { app.anim_value("drawer") } else { if app.queue_drawer_open { 1.0 } else { 0.0 } };
    if !app.queue_drawer_open && open_value <= 0.01 { return None; }
    let t = app.tokens; let mode = app.settings.ui_mode; let glass = mode == UiMode::Glass; let g = t.glass;
    let bright = if glass { g.text_bright } else { t.text_bright }; let muted = if glass { g.text_muted } else { t.text_muted };
    let pill_btn = |label: &'static str, msg: Message, color: crate::theme::Rgba, enabled: bool| -> Element<'static, Message> {
        button(txt(label, 11.0, if enabled { color } else { muted }, ui_regular(mode)))
            .padding([6, 12])
            .on_press_maybe(if enabled { Some(msg) } else { None })
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                if glass {
                    button::Style {
                        background: Some(Background::Color(c(if hovered { g.row_hover } else { g.row }))),
                        text_color: c(if enabled { if hovered { g.text_bright } else { color } } else { muted }),
                        border: Border { color: c(if hovered && enabled { g.accent } else { g.border }), width: 1.0, radius: 999.0.into() },
                        shadow: Shadow { color: c(g.highlight), offset: iced::Vector::new(0.0, 1.0), blur_radius: 0.0 },
                        snap: true,
                    }
                } else {
                    btn_style(t, mode, ButtonKind::Subtle, status)
                }
            })
            .into()
    };
    let header = row![
        column![txt("Up Next", 16.0, bright, ui_weight(mode, iced::font::Weight::Bold)), txt(format!("{} queued · current first", app.queue.len()), 11.0, muted, ui_regular(mode))].spacing(2).width(Fill),
        pill_btn(if glass {"Clear"} else {"[ CLEAR ]"}, Message::QueueClear, if glass { g.text } else { t.text_muted }, true),
        pill_btn(if glass {"Close"} else {"[ X ]"}, Message::CloseQueueDrawer, if glass { g.text } else { t.text_muted }, true),
    ].spacing(8).align_y(Alignment::Center).width(Fill);
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    for (idx, entry) in app.queue.iter().enumerate() {
        let track = app.tracks.iter().find(|x| x.id == entry.track_id);
        let title = track.map(|x| x.title.clone()).unwrap_or_else(|| format!("Missing track ({})", entry.track_id));
        let author = track.map(|x| x.author.clone()).unwrap_or_default();
        let cur = app.current_entry_id.as_deref() == Some(entry.entry_id.as_str());
        let color = if cur { if glass { g.accent } else { t.border_bright } } else { bright };
        let icon_action = |bytes: &'static [u8], enabled: bool, msg: Option<Message>, danger: bool| -> Element<'static, Message> {
            let fg = if !enabled { muted.with_alpha(0.35) } else if danger { crate::theme::hex("#fca5a5") } else { if glass { g.text_muted } else { t.text_muted } };
            button(icon(bytes, 12.0, c(fg))).width(28).height(28).padding(8).on_press_maybe(msg).style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                if glass { button::Style { background: if hovered && enabled { Some(Background::Color(c(g.row_hover))) } else { None }, text_color: c(if hovered && enabled { g.text_bright } else { fg }), border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() }, shadow: Shadow::default(), snap: true } }
                else { btn_style(t, mode, ButtonKind::Subtle, status) }
            }).into()
        };
        let up = icon_action(icons::CHEVRON_UP, idx > 0, if idx==0 {None} else {Some(Message::QueueMove{entry_id:entry.entry_id.clone(),direction:-1})}, false);
        let down = icon_action(icons::CHEVRON_DOWN, idx+1 < app.queue.len(), if idx+1>=app.queue.len() {None} else {Some(Message::QueueMove{entry_id:entry.entry_id.clone(),direction:1})}, false);
        let rm = button(txt("×", 15.0, if glass { crate::theme::hex("#fca5a5") } else { t.danger }, ui_regular(mode))).width(28).height(28).padding(0).on_press(Message::QueueRemove(entry.entry_id.clone())).style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            if glass { button::Style { background: if hovered { Some(Background::Color(c(crate::theme::rgba_hex("#ef4444", 0.14)))) } else { None }, text_color: c(crate::theme::hex("#fca5a5")), border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() }, shadow: Shadow::default(), snap: true } } else { btn_style(t, mode, ButtonKind::Subtle, status) }
        });
        let play = button(column![container(txt(title,12.0,color,ui_weight(mode,iced::font::Weight::Semibold))).width(Length::Fixed(170.0)).clip(true),container(txt(author,10.0,muted,ui_regular(mode))).width(Length::Fixed(170.0)).clip(true)].spacing(1).align_x(Alignment::Start)).padding(iced::Padding{top:6.0,right:8.0,bottom:6.0,left:8.0}).width(Fill).on_press(Message::PlayQueueEntry(entry.entry_id.clone())).style(move |_, status| { let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed); button::Style { background: Some(Background::Color(c(if cur { g.accent_soft.with_alpha(if glass {0.55} else {1.0}) } else if hovered { if glass { g.row_hover } else { t.hover } } else { if glass { g.row.with_alpha(0.14) } else { crate::theme::Rgba::rgba(0,0,0,0.0) } }))), text_color: c(color), border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass {10.0.into()} else {0.0.into()} }, shadow: Shadow::default(), snap: true } });
        let pw = iced::widget::mouse_area(play).on_right_press(Message::OpenContextMenu{track_id:entry.track_id.clone(),source:ContextSource::Queue,playlist_id:None});
        rows.push(container(row![pw,up,down,rm].spacing(4).align_y(Alignment::Center).width(Fill)).width(Fill).padding([3,0]).into());
    }
    if rows.is_empty() { rows.push(txt("Queue is empty.", 12.0, muted, ui_regular(mode))); }
    let list = scrollable(column(rows).spacing(2).width(Fill).padding(iced::Padding{top:0.0,right:4.0,bottom:28.0,left:0.0})).height(Fill).width(Fill).style(scroll_style(t,mode));
    let sleep = row![
        txt(format!("Sleep timer: {}", app.sleep_timer_label()), 11.0, muted, ui_regular(mode)), space().width(Fill),
        pill_btn(if glass {"Cycle Timer"} else {"[ SLEEP TIMER ]"}, Message::CycleSleepTimer, if glass { g.text } else { t.text_bright }, true),
        pill_btn(if glass {"Shortcuts ?"} else {"[ ? ]"}, Message::ToggleShortcuts, if glass { g.text_muted } else { t.text_muted }, true),
    ].spacing(8).align_y(Alignment::Center).width(Fill);
    let glass_effects = glass && app.settings.glass_effects;
    let panel = container(column![header,list,container(sleep).padding(iced::Padding{top:10.0,right:0.0,bottom:0.0,left:0.0})].width(Fill).height(Fill)).width(Length::Fixed(430.0)).height(Fill).padding(14.0)
        .style(move |_| frosted_panel_style(t, mode, glass_effects, 20.0));
    let open_t = crate::state::ease_out_cubic(open_value.clamp(0.0, 1.0));
    let backdrop_alpha = (if glass { if app.settings.glass_effects { 0.34 } else { 0.46 } } else { 0.55 }) * open_t;
    let backdrop = button(space()).width(Fill).height(Fill).on_press(Message::CloseQueueDrawer).style(move |_,_| button::Style{background:Some(Background::Color(Color::from_rgba(0.0,0.0,0.0,backdrop_alpha))),text_color:Color::TRANSPARENT,border:Border::default(),shadow:Shadow::default(),snap:true});
    let layer = container(row![space().width(Fill),panel].width(Fill).height(Fill).padding(iced::Padding{top:12.0 + (1.0 - open_t) * 8.0, right:12.0 + (1.0 - open_t) * 28.0, bottom:100.0, left:0.0})).width(Fill).height(Fill);
    let mut layers = stack(vec![backdrop.into(), layer.into()]);
    if let Some(snapshot) = glass_snapshot_layer(app) {
        layers = layers.push_under(snapshot);
    }
    Some(layers.into())
}
