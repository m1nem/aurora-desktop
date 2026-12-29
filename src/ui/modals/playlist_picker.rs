use iced::widget::{button, column, container, row, scrollable, space, stack, text_input};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, Message};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{btn_style, ButtonKind, c, frosted_panel_style, glass_snapshot_layer, input_style, panel_style, scroll_style, txt, ui_regular, ui_weight};
pub fn view(app: &App) -> Element<'_, Message> {
    let Some(track_id)=app.playlist_picker_track.clone() else { return space().into(); };
    let t=app.tokens; let mode=app.settings.ui_mode; let glass=mode==UiMode::Glass; let g=t.glass;
    let bright=if glass {g.text_bright} else {t.text_bright}; let muted=if glass {g.text_muted} else {t.text_muted};
    let title=app.tracks.iter().find(|x|x.id==track_id).map(|x|x.title.clone()).unwrap_or_else(||track_id.clone());
    let mut rows:Vec<Element<'_,Message>>=app.playlists.iter().map(|p|{ let count=p.track_ids.iter().filter(|id|**id==track_id).count(); button(row![txt(p.name.clone(),12.0,bright,ui_regular(mode)),space().width(Fill),txt(if count>0 {format!("In playlist ×{count}")} else {"Add".into()},10.0,if glass {g.accent} else {t.border_bright},ui_regular(mode))].align_y(Alignment::Center).width(Fill)).width(Fill).padding([7,10]).on_press(Message::AddTrackToPlaylist{playlist_id:p.id.clone(),track_id:track_id.clone()}).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s)).into()}).collect();
    if rows.is_empty(){rows.push(txt("No playlists yet. Create one below.",11.0,muted,ui_regular(mode)));}
    let input=text_input("New playlist name",&app.add_menu_new_name).id("aurora-playlist-picker-input").on_input(Message::AddMenuNewNameChanged).on_submit(Message::CreatePlaylistAndAdd(track_id.clone())).padding([8,12]).size(12.0).font(ui_regular(mode)).style(input_style(t,mode,glass,!glass));
    let create=button(txt(if glass {"Create & Add"} else {"[ CREATE & ADD ]"},11.0,if glass {g.accent_contrast} else {t.text_bright},ui_weight(mode,iced::font::Weight::Semibold))).padding([7,10]).on_press(Message::CreatePlaylistAndAdd(track_id)).style(move |_,s| btn_style(t,mode,ButtonKind::Primary,s));
    let panel=container(column![row![column![txt("Add to Playlist",15.0,bright,ui_weight(mode,iced::font::Weight::Bold)),txt(format!("Choose a playlist for \"{title}\""),11.0,muted,ui_regular(mode))].spacing(2).width(Fill), button(txt(if glass {"Close"} else {"[ CLOSE ]"},11.0,muted,ui_regular(mode))).padding([5,9]).on_press(Message::ClosePlaylistPicker).style(move |_,s| btn_style(t,mode,ButtonKind::Subtle,s))].align_y(Alignment::Center).width(Fill), scrollable(column(rows).spacing(4).width(Fill)).height(Length::Fixed(220.0)).width(Fill).style(scroll_style(t,mode)), row![container(input).width(Fill), create].spacing(8).align_y(Alignment::Center).width(Fill)].spacing(12).width(Fill)).width(Length::Fixed(460.0)).padding(18.0)
        .style(move |_| frosted_panel_style(t, mode, glass && app.settings.glass_effects, 20.0));
    let backdrop=button(space()).width(Fill).height(Fill).on_press(Message::ClosePlaylistPicker).style(move |_,_| button::Style{background:Some(Background::Color(c(if glass {g.scrim} else {Rgba::rgba(0,0,0,0.70)}))),text_color:Color::TRANSPARENT,border:Border::default(),shadow:Shadow::default(),snap:true});
    let mut layers = stack(vec![backdrop.into(), container(container(panel).width(Fill).height(Fill).center_x(Fill).center_y(Fill)).width(Fill).height(Fill).into()]);
    if let Some(snapshot) = glass_snapshot_layer(app) { layers = layers.push_under(snapshot); }
    layers.into()
}
