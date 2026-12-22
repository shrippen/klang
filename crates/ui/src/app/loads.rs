//! The loads QML asks for: each hands its job to the core and returns the id of its report.

use std::pin::Pin;

use cxx_qt_lib::QString;

use super::{qobject, s};

impl qobject::KlangApp {
    pub(super) fn load_catalog(self: Pin<&mut Self>, count: i32) -> i32 {
        self.core().load_catalog(count.max(1) as usize)
    }

    pub(super) fn load_sounds(self: Pin<&mut Self>, ids: &QString) -> i32 {
        let ids: Vec<String> = serde_json::from_str(&s(ids)).unwrap_or_default();
        self.core().load_sounds(&ids)
    }

    pub(super) fn load_shelf(self: Pin<&mut Self>, order: &QString, count: i32) -> i32 {
        self.core().load_shelf(&s(order), count.max(1) as usize)
    }

    pub(super) fn load_album(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.core().load_album(&s(id))
    }

    pub(super) fn load_history(self: Pin<&mut Self>) -> i32 {
        self.core().load_history()
    }

    pub(super) fn describe(self: Pin<&mut Self>, text: &QString, count: i32) -> i32 {
        self.core().describe(&s(text), count.max(1) as usize)
    }

    pub(super) fn find(self: Pin<&mut Self>, text: &QString, count: i32) -> i32 {
        self.core().load_found(&s(text), count.max(1) as usize)
    }

    pub(super) fn load_albums(
        self: Pin<&mut Self>,
        order: &QString,
        count: i32,
        offset: i32,
    ) -> i32 {
        let (count, offset) = (count.max(1) as usize, offset.max(0) as usize);
        self.core().load_albums(&s(order), count, offset)
    }

    pub(super) fn load_genres(self: Pin<&mut Self>) -> i32 {
        self.core().load_genres()
    }

    pub(super) fn load_artist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.core().load_artist(&s(id))
    }

    pub(super) fn load_playlists(self: Pin<&mut Self>) -> i32 {
        self.core().load_playlists()
    }

    pub(super) fn load_playlist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.core().load_playlist(&s(id))
    }

    pub(super) fn add_to_playlist(self: Pin<&mut Self>, id: &QString, ids: &QString) -> i32 {
        let ids: Vec<String> = serde_json::from_str(&s(ids)).unwrap_or_default();
        self.core().add_to_playlist(&s(id), ids)
    }

    pub(super) fn new_playlist(self: Pin<&mut Self>, name: &QString, ids: &QString) -> i32 {
        let ids: Vec<String> = serde_json::from_str(&s(ids)).unwrap_or_default();
        self.core().new_playlist(&s(name), ids)
    }

    pub(super) fn rename_playlist(self: Pin<&mut Self>, id: &QString, name: &QString) -> i32 {
        self.core().rename_playlist(&s(id), &s(name))
    }

    pub(super) fn delete_playlist(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.core().delete_playlist(&s(id))
    }

    pub(super) fn pl_remove(self: Pin<&mut Self>, id: &QString, index: i32, song: &QString) -> i32 {
        let index = index.max(0) as usize;
        self.core().remove_from_playlist(&s(id), index, &s(song))
    }

    pub(super) fn pl_move(
        self: Pin<&mut Self>,
        id: &QString,
        from: i32,
        to: i32,
        song: &QString,
    ) -> i32 {
        let (from, to) = (from.max(0) as usize, to.max(0) as usize);
        self.core().move_in_playlist(&s(id), from, to, &s(song))
    }

    pub(super) fn load_picks(self: Pin<&mut Self>) -> i32 {
        self.core().load_picks()
    }

    pub(super) fn load_unheard(self: Pin<&mut Self>, count: i32) -> i32 {
        self.core().load_unheard(count.max(1) as usize)
    }

    pub(super) fn load_lately(self: Pin<&mut Self>, count: i32) -> i32 {
        self.core().load_lately(count.max(1) as usize)
    }

    pub(super) fn load_later(self: Pin<&mut Self>) -> i32 {
        self.core().load_later()
    }

    pub(super) fn note_later(mut self: Pin<&mut Self>, id: &QString) {
        self.as_mut().core().note_later(&s(id));
        self.refresh_later_ids();
    }

    pub(super) fn unnote_later(mut self: Pin<&mut Self>, id: &QString) {
        self.as_mut().core().unnote_later(&s(id));
        self.refresh_later_ids();
    }

    /// `laterIds` as the list is now.
    pub(super) fn refresh_later_ids(mut self: Pin<&mut Self>) {
        let ids = self.as_mut().core().later_ids();
        self.set_later_ids(QString::from(&ids));
    }

    pub(super) fn load_lyrics(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.core().load_lyrics(&s(id))
    }

    pub(super) fn load_wave(self: Pin<&mut Self>, id: &QString) -> i32 {
        self.core().load_wave(&s(id))
    }
}
