use iced::widget::{button, column, container, row, scrollable, space, stack, text_input};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow};
use crate::state::{App, Message};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{c, frosted_surface, input_style, scroll_style, txt, ui_regular, ui_weight};
use crate::ui::widgets::{anim_button, anim_pill_button, AnimButtonKind};
pub fn view(app: &App) -> Element<'_, Message> {
    let Some(track_id)=app.playlist_picker_track.clone() else { return space().into(); };
    let t=app.tokens; let mode=app.settings.ui_mode; let glass=mode==UiMode::Glass; let g=t.glass;
    let bright=if glass {g.text_bright} else {t.text_bright}; let muted=if glass {g.text_muted} else {t.text_muted};
    let title=app.tracks.iter().find(|x|x.id==track_id).map(|x|x.title.clone()).unwrap_or_else(||track_id.clone());
    let mut rows:Vec<Element<'_,Message>>=app.playlists.iter().map(|p|{
        let count=p.track_ids.iter().filter(|id|**id==track_id).count();
        let id = format!("playlist-picker-{}", p.id);
        anim_button(
            app,
            &id,
            AnimButtonKind::Subtle,
            false,
            true,
            iced::Padding { top: 7.0, right: 10.0, bottom: 7.0, left: 10.0 },
            Fill,
            Length::Shrink,
            if glass { 10.0 } else { 0.0 },
            Some(Message::AddTrackToPlaylist{playlist_id:p.id.clone(),track_id:track_id.clone()}),
            move |look| row![
                txt(p.name.clone(),12.0,look.fg,ui_regular(mode)),
                space().width(Fill),
                txt(if count>0 {format!("In playlist ×{count}")} else {"Add".into()},10.0,look.fg,ui_regular(mode))
            ].align_y(Alignment::Center).width(Fill).into()
        ).into()
    }).collect();
    if rows.is_empty(){rows.push(txt("No playlists yet. Create one below.",11.0,muted,ui_regular(mode)));}
    let input=text_input("New playlist name",&app.add_menu_new_name).id("aurora-playlist-picker-input").on_input(Message::AddMenuNewNameChanged).on_submit(Message::CreatePlaylistAndAdd(track_id.clone())).padding([8,12]).size(12.0).font(ui_regular(mode)).style(input_style(t,mode,glass,!glass));
    let create=anim_pill_button(app,"playlist-picker-create",if glass {"Create & Add"} else {"[ CREATE & ADD ]"},AnimButtonKind::Primary,false,true,Some(Message::CreatePlaylistAndAdd(track_id)));
    let panel_body = column![row![column![txt("Add to Playlist",15.0,bright,ui_weight(mode,iced::font::Weight::Bold)),txt(format!("Choose a playlist for \"{title}\""),11.0,muted,ui_regular(mode))].spacing(2).width(Fill), anim_pill_button(app,"playlist-picker-close",if glass {"Close"} else {"[ CLOSE ]"},AnimButtonKind::Subtle,false,true,Some(Message::ClosePlaylistPicker))].align_y(Alignment::Center).width(Fill), scrollable(column(rows).spacing(4).width(Fill)).id(iced::widget::Id::new("aurora-playlist-picker-scroll")).height(Length::Fixed(220.0)).width(Fill).style(scroll_style(t,mode)), row![container(input).width(Fill), create].spacing(8).align_y(Alignment::Center).width(Fill)].spacing(12).width(Fill);
    let panel = container(frosted_surface(app, panel_body.into(), 20.0, iced::Padding::from(18))).width(Length::Fixed(460.0));
    let backdrop=button(space()).width(Fill).height(Fill).on_press(Message::ClosePlaylistPicker).style(move |_,_| button::Style{background:Some(Background::Color(c(if glass {g.scrim} else {t.bg.mix(crate::theme::Rgba::rgb(0,0,0),0.55).with_alpha(0.62)}))),text_color:Color::TRANSPARENT,border:Border::default(),shadow:Shadow::default(),snap:true});
    stack(vec![backdrop.into(), container(container(panel).width(Fill).height(Fill).center_x(Fill).center_y(Fill)).width(Fill).height(Fill).into()]).into()
}
