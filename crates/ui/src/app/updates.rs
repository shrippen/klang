//! What the service told, into the properties and signals.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::{Found, Levels, Live, Page, Property, Update};

use super::qobject;

impl qobject::KlangApp {
    pub(super) fn poll(mut self: Pin<&mut Self>) {
        let updates = self.as_mut().link().poll();
        for update in updates {
            self.as_mut().apply(update);
        }
    }

    fn apply(mut self: Pin<&mut Self>, update: Update) {
        match update {
            Update::Set { property, value } => self.put(property, QString::from(value.text())),
            Update::Levels(levels) => self.levels(levels),
            Update::Trouble(why) => self.set_trouble(QString::from(&why)),
            Update::Haptik(said) => self.haptik(said.text()),
            Update::Loaded { id, kind, outcome } => self.loaded(
                id,
                QString::from(kind.name()),
                QString::from(outcome.word()),
                QString::from(outcome.reason()),
            ),
            Update::Cover { id, size, url } => {
                self.cover_ready(QString::from(&id), size as i32, QString::from(&url));
            }
            Update::Ready { ready, muse } => {
                self.as_mut().set_ready(ready);
                self.set_muse(muse);
            }
            Update::Raise => self.raise_asked(),
            Update::Quit => self.quit_asked(),
        }
    }

    fn put(self: Pin<&mut Self>, property: Property, json: QString) {
        match property {
            Property::Player(property) => self.put_live(property, json),
            Property::Library(property) => self.put_found(property, json),
            Property::Page(property) => self.put_page(property, json),
        }
    }

    fn put_live(self: Pin<&mut Self>, property: Live, json: QString) {
        match property {
            Live::Status => self.set_status(json),
            Live::Queue => self.set_queue(json),
            Live::Begun => self.set_begun(json),
            Live::Marks => self.set_marks(json),
            Live::Connection => self.set_connection(json),
            Live::Settings => self.set_settings(json),
        }
    }

    fn put_found(self: Pin<&mut Self>, property: Found, json: QString) {
        match property {
            Found::Catalog => self.set_catalog(json),
            Found::Shelf => self.set_shelf(json),
            Found::History => self.set_history(json),
            Found::Described => self.set_described(json),
            Found::Found => self.set_found(json),
            Found::Albums => self.set_albums(json),
            Found::Genres => self.set_genres(json),
            Found::Artist => self.set_artist(json),
        }
    }

    fn put_page(self: Pin<&mut Self>, property: Page, json: QString) {
        match property {
            Page::Playlists => self.set_playlists(json),
            Page::Playlist => self.set_playlist(json),
            Page::Picks => self.set_picks(json),
            Page::Lately => self.set_lately(json),
            Page::Later => self.set_later(json),
            Page::LaterIds => self.set_later_ids(json),
            Page::Unheard => self.set_unheard(json),
            Page::Lyrics => self.set_lyrics(json),
            Page::Wave => self.set_wave(json),
        }
    }

    fn levels(mut self: Pin<&mut Self>, levels: Levels) {
        self.as_mut().set_level(levels.level);
        self.as_mut().set_low(levels.low);
        self.as_mut().set_mid(levels.mid);
        self.as_mut().set_high(levels.high);
        self.as_mut().set_beats(levels.beats);
        self.set_spectrum(QString::from(levels.spectrum.text()));
    }

    /// Sets the `haptik` part of `connection`.
    fn haptik(self: Pin<&mut Self>, said: &str) {
        let mut connection: serde_json::Value =
            serde_json::from_str(&self.connection().to_string()).unwrap_or_default();
        connection["haptik"] = serde_json::from_str(said).unwrap_or_default();
        self.set_connection(QString::from(&connection.to_string()));
    }
}
