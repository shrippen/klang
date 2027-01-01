//! The loads QML asks for: each asks the service and returns the id of its report.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::{
    BySound, Command, Endless, Lists, Load, Local, Past, Query, Shelves, WayBy, WayEnd, What,
    WorkedOut, Write,
};

use super::{list, qobject, s};

/// An id as QML passes it: "" for none.
fn given(id: &QString) -> Option<String> {
    Some(s(id)).filter(|id| !id.is_empty())
}

impl qobject::KlangApp {
    /// The id of the report.
    pub(super) fn id_of(self: Pin<&mut Self>, load: Load) -> i32 {
        self.link().load(load)
    }

    pub(super) fn load_catalog(self: Pin<&mut Self>, count: i32) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::BySound(BySound::Catalog { count }))
    }

    pub(super) fn load_catalog_with(self: Pin<&mut Self>, count: i32, id: &QString) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::BySound(BySound::CatalogWith { count, id: s(id) }))
    }

    pub(super) fn load_sounds(self: Pin<&mut Self>, ids: &QString) -> i32 {
        self.id_of(Load::BySound(BySound::Sounds { ids: list(ids) }))
    }

    pub(super) fn load_shelf(self: Pin<&mut Self>, order: &QString, count: i32) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::Albums(Shelves::Shelf {
            order: s(order),
            count,
        }))
    }

    pub(super) fn load_album(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Albums(Shelves::One { id: s(id) }))
    }

    pub(super) fn load_history(self: Pin<&mut Self>, years: &QString) -> i32 {
        let years = serde_json::from_str(&s(years)).unwrap_or_default();
        self.id_of(Load::Past(Past::History { years }))
    }

    pub(super) fn load_heard(self: Pin<&mut Self>, from: f64, to: f64, named: i32) -> i32 {
        self.id_of(Load::Past(Past::Heard {
            from: from as i64,
            to: to as i64,
            named: named.max(0) as usize,
        }))
    }

    pub(super) fn load_on_day(self: Pin<&mut Self>, spans: &QString, named: i32) -> i32 {
        let spans = serde_json::from_str(&s(spans)).unwrap_or_default();
        self.id_of(Load::Past(Past::OnDay {
            spans,
            named: named.max(0) as usize,
        }))
    }

    pub(super) fn load_diary(self: Pin<&mut Self>, spans: &QString) -> i32 {
        let spans = serde_json::from_str(&s(spans)).unwrap_or_default();
        self.id_of(Load::Past(Past::Diary { spans }))
    }

    pub(super) fn describe(self: Pin<&mut Self>, text: &QString, count: i32) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::Describe {
            text: s(text),
            count,
        })
    }

    pub(super) fn find(self: Pin<&mut Self>, text: &QString, count: i32) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::Find {
            text: s(text),
            count,
        })
    }

    pub(super) fn load_albums(
        self: Pin<&mut Self>,
        order: &QString,
        count: i32,
        offset: i32,
    ) -> i32 {
        self.id_of(Load::Albums(Shelves::Page {
            order: s(order),
            count: count.max(1) as usize,
            offset: offset.max(0) as usize,
        }))
    }

    pub(super) fn load_genres(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Genres)
    }

    pub(super) fn load_outputs(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Local(Local::Outputs))
    }

    pub(super) fn load_artist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Artist { id: s(id) })
    }

    pub(super) fn load_way(
        self: Pin<&mut Self>,
        from_what: &QString,
        from: &QString,
        to_what: &QString,
        to: &QString,
        count: i32,
        by: &QString,
    ) -> i32 {
        let end = |what: &QString, id: &QString| WayEnd {
            what: What::parse(&s(what)),
            id: s(id),
        };
        self.id_of(Load::Way {
            from: end(from_what, from),
            to: end(to_what, to),
            count: count.max(2) as usize,
            by: WayBy::parse(&s(by)),
        })
    }

    pub(super) fn load_playlists(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Lists(Lists::Playlists))
    }

    pub(super) fn load_playlist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Lists(Lists::Playlist { id: s(id) }))
    }

    pub(super) fn smooth_playlist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Lists(Lists::Smooth { id: s(id) }))
    }

    pub(super) fn load_suggestions(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Lists(Lists::Suggest { id: s(id) }))
    }

    pub(super) fn load_rules(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Lists(Lists::Rules { id: given(id) }))
    }

    pub(super) fn save_rules(
        self: Pin<&mut Self>,
        id: &QString,
        name: &QString,
        rules: &QString,
    ) -> i32 {
        self.id_of(Load::Write(Write::SaveRules {
            id: given(id),
            name: s(name),
            rules: s(rules),
        }))
    }

    pub(super) fn add_to_playlist(self: Pin<&mut Self>, id: &QString, ids: &QString) -> i32 {
        self.id_of(Load::Write(Write::Add {
            id: s(id),
            ids: list(ids),
        }))
    }

    pub(super) fn new_playlist(self: Pin<&mut Self>, name: &QString, ids: &QString) -> i32 {
        self.id_of(Load::Write(Write::New {
            name: s(name),
            ids: list(ids),
        }))
    }

    pub(super) fn rename_playlist(self: Pin<&mut Self>, id: &QString, name: &QString) -> i32 {
        self.id_of(Load::Write(Write::Rename {
            id: s(id),
            name: s(name),
        }))
    }

    pub(super) fn delete_playlist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Write(Write::Delete { id: s(id) }))
    }

    pub(super) fn pl_remove(self: Pin<&mut Self>, id: &QString, index: i32, song: &QString) -> i32 {
        self.id_of(Load::Write(Write::Remove {
            id: s(id),
            index: index.max(0) as usize,
            song: s(song),
        }))
    }

    pub(super) fn pl_move(
        self: Pin<&mut Self>,
        id: &QString,
        from: i32,
        to: i32,
        song: &QString,
    ) -> i32 {
        self.id_of(Load::Write(Write::Move {
            id: s(id),
            from: from.max(0) as usize,
            to: to.max(0) as usize,
            song: s(song),
        }))
    }

    pub(super) fn load_picks(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Albums(Shelves::Picks))
    }

    pub(super) fn load_unheard(self: Pin<&mut Self>, count: i32) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::Albums(Shelves::Unheard { count }))
    }

    pub(super) fn load_lately(self: Pin<&mut Self>, count: i32) -> i32 {
        let count = count.max(1) as usize;
        self.id_of(Load::Albums(Shelves::Lately { count }))
    }

    pub(super) fn load_later(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Albums(Shelves::Later))
    }

    pub(super) fn note_later(mut self: Pin<&mut Self>, id: &QString) {
        self.as_mut().tell(Command::NoteLater { id: s(id) });
        self.refresh_later_ids();
    }

    pub(super) fn unnote_later(mut self: Pin<&mut Self>, id: &QString) {
        self.as_mut().tell(Command::UnnoteLater { id: s(id) });
        self.refresh_later_ids();
    }

    /// `laterIds` as the list is now.
    fn refresh_later_ids(mut self: Pin<&mut Self>) {
        let ids = self.as_mut().ask(Query::LaterIds, "[]");
        self.set_later_ids(ids);
    }

    pub(super) fn load_lyrics(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Lyrics { id: s(id) })
    }

    pub(super) fn load_album_notes(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::AlbumNotes { id: s(id) })
    }

    pub(super) fn load_wave(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::WorkedOut(WorkedOut::Wave { id: s(id) }))
    }

    pub(super) fn load_wave_fine(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::WorkedOut(WorkedOut::WaveFine { id: s(id) }))
    }

    pub(super) fn load_grid(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::WorkedOut(WorkedOut::Grid { id: s(id) }))
    }

    pub(super) fn load_stations(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Endless(Endless::Stations))
    }

    pub(super) fn load_radios(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Endless(Endless::Radios))
    }

    pub(super) fn load_places(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Endless(Endless::Places))
    }

    pub(super) fn load_place(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Endless(Endless::Place { id: s(id) }))
    }

    pub(super) fn find_places(self: Pin<&mut Self>, text: &QString) -> i32 {
        self.id_of(Load::Endless(Endless::FindPlaces { text: s(text) }))
    }

    pub(super) fn find_headphones(self: Pin<&mut Self>, text: &QString) -> i32 {
        self.id_of(Load::Local(Local::FindHeadphones { text: s(text) }))
    }

    pub(super) fn load_kept(self: Pin<&mut Self>) -> i32 {
        self.id_of(Load::Endless(Endless::KeptStations))
    }

    pub(super) fn keep_station(self: Pin<&mut Self>, id: &QString) {
        self.tell(Command::KeepStation { id: s(id) });
    }

    pub(super) fn drop_station(self: Pin<&mut Self>, id: &QString) {
        self.tell(Command::DropStation { id: s(id) });
    }

    pub(super) fn order_radios(self: Pin<&mut Self>, ids: &QString) {
        let ids = serde_json::from_str(&s(ids)).unwrap_or_default();
        self.tell(Command::OrderRadios { ids });
    }

    pub(super) fn order_kept(self: Pin<&mut Self>, ids: &QString) {
        let ids = serde_json::from_str(&s(ids)).unwrap_or_default();
        self.tell(Command::OrderKept { ids });
    }

    pub(super) fn tune_station(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Endless(Endless::TuneStation { id: s(id) }))
    }

    pub(super) fn tune(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Endless(Endless::Tune { id: s(id) }))
    }

    pub(super) fn tune_live(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.id_of(Load::Endless(Endless::TuneLive { id: s(id) }))
    }
}
