//! The stations of the world's radios the person keeps (`stations.yaml`, the player's). The
//! window is told them as they stand against the list at hand: with the yes only, so without
//! it none is found gone and nothing goes out.

use klang_player::RadioAge;
use klang_wire::{Page, Property};

use super::{Brought, Core, Kind, Update, tell};
use crate::lang::Lang;
use crate::views;

impl Core {
    /// The kept stations into `kept`. The list they are looked up in is read for it, the one
    /// on disk where there is one.
    pub(crate) fn load_kept(&mut self) -> i32 {
        let (atlas, settings) = (self.atlas.clone(), self.settings.clone());
        self.spawn(Kind::Kept, move |library| {
            let count = library.kept_stations().len();
            if count > 0 && settings.get().radio_browser {
                atlas.warm(&library, &settings, RadioAge::Any);
            }
            Ok(Brought::kept(count))
        })
    }

    /// Keeps a station of the list at hand.
    pub(crate) fn keep_station(&self, id: &str) {
        let (Some(library), Some(list)) = (self.library(), self.listed_now()) else {
            return;
        };
        if let Some(station) = list.stations.iter().find(|station| station.id == id) {
            library.keep_station(station, &list.places[station.place]);
        }
    }

    pub(crate) fn drop_station(&self, id: &str) {
        if let Some(library) = self.library() {
            library.drop_station(id);
        }
    }

    pub(crate) fn told_kept(&self) -> Update {
        let library = self.library();
        let kept = library.map(|library| library.kept_stations());
        let list = self.listed_now();
        let json = views::kept(&kept.unwrap_or_default(), list.as_deref(), Lang::from_env());
        tell::set(Property::Page(Page::Kept), json.to_string())
    }
}
