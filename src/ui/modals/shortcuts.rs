use iced::widget::{button, column, container, row, space, stack};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{btn_style, ButtonKind, c, frosted_panel_style, glass_snapshot_layer, panel_style, regular, txt, ui_regular, ui_weight};
const ITEMS: [(&str,&str);15] = [("Space","Play / Pause"),("← / →","Seek 5 seconds"),("↑ / ↓","Volume up / down"),("M","Mute / unmute"),("S","Toggle shuffle"),("R","Cycle repeat"),("L","Toggle Lyrics"),("F","Toggle Full Mode"),("Ctrl+F","Open Search and focus input"),("?","Toggle shortcuts overlay"),("Ctrl+/","Toggle shortcuts overlay"),("Esc","Close overlays / menus"),("Right-click track","Context menu (Like, Play Next, Add to Queue…)"),("Drop files","Import audio files or folders"),("Queue button","Up Next drawer + sleep timer")];
pub fn view(app: &App) -> Element<'_, Message> {
    let t=app.tokens; let mode=app.settings.ui_mode; let glass=mode==UiMode::Glass; let g=t.glass;
    let bright=if glass {g.text_bright} else {t.text_bright}; let muted=if glass {g.text_muted} else {t.text_muted};
    let rows: Vec<Element<'_, Message>> = ITEMS.iter().map(|(k,d)| row![container(txt(*k,11.0,if glass {g.accent} else {t.border_bright},regular())).width(Length::Fixed(150.0)), txt(*d,12.0,if glass {g.text} else {t.text},ui_regular(mode))].spacing(10).align_y(Alignment::Center).width(Fill).into()).collect();
    let panel=container(column![row![column![txt("Keyboard Shortcuts",16.0,bright,ui_weight(mode,iced::font::Weight::Bold)),txt("Global shortcuts · press ? or Esc to close",11.0,muted,ui_regular(mode))].spacing(2).width(Fill), button(txt(if glass {"Close"} else {"[ CLOSE ]"},11.0,muted,ui_regular(mode))).padding([5,9]).on_press(Message::CloseShortcuts).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s))].align_y(Alignment::Center).width(Fill), column(rows).spacing(8).width(Fill)].spacing(10).width(Fill)).width(Length::Fixed(620.0)).padding(18.0)
        .style(move |_| frosted_panel_style(t, mode, glass && app.settings.glass_effects, 20.0));
    let backdrop=button(space()).width(Fill).height(Fill).on_press(Message::CloseShortcuts).style(move |_,_| button::Style{background:Some(Background::Color(c(if glass {g.scrim} else {crate::theme::rgba_hex("#000000",0.70)}))),text_color:Color::TRANSPARENT,border:Border::default(),shadow:Shadow::default(),snap:true});
    let mut layers = stack(vec![backdrop.into(), container(container(panel).width(Fill).height(Fill).center_x(Fill).center_y(Fill)).width(Fill).height(Fill).into()]);
    if let Some(snapshot) = glass_snapshot_layer(app) { layers = layers.push_under(snapshot); }
    layers.into()
}
