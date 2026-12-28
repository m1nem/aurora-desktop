pub mod developers;
pub mod home;
pub mod library;
pub mod marketplace;
pub mod playlists;
pub mod search;
pub mod settings;
pub mod track;

use iced::Element;

use crate::state::{App, Message};

pub fn view(app: &App) -> Element<'_, Message> {
    match &app.route {
        crate::state::Route::Home => home::view(app),
        crate::state::Route::Search => search::view(app),
        crate::state::Route::Library => library::view(app),
        crate::state::Route::Playlists => playlists::view(app),
        crate::state::Route::Marketplace => marketplace::view(app),
        crate::state::Route::Settings => settings::view(app),
        crate::state::Route::Developers => developers::view(app),
        crate::state::Route::Track(id) => track::view(app, id),
    }
}
