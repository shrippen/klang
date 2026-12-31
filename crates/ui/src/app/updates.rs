//! What the service told, into the properties and signals.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::{Found, Levels, Live, Page, Property, TOKEN_VAR, Update};

use super::qobject;

impl qobject::KlangApp {
    pub(super) fn poll(mut self: Pin<&mut Self>) {
        let updates = self.as_mut().link().poll();
        for update in updates {
            self.as_mut().apply(update);
        }
    }

    // Told again is news again: a banner closed over the same words comes back.
    fn troubled(self: Pin<&mut Self>, why: QString) {
        if *self.trouble() == why {
            return self.trouble_changed();
        }
        self.set_trouble(why);
    }

    fn apply(mut self: Pin<&mut Self>, update: Update) {
        match update {
            Update::Set { property, value } => self.put(property, QString::from(value.text())),
            Update::Levels(levels) => self.levels(levels),
            Update::Head { yaw } => self.set_head_yaw(yaw),
            Update::Wave(wave) => self.heard_samples(wave),
            Update::Trouble(why) => self.troubled(QString::from(&why)),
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
            Update::Raise { token, show } => {
                activate_with(klang_wire::usable_token(token));
                self.raise_asked(QString::from(show.word()), QString::from(&show.at()));
            }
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
            Live::Presets => self.set_presets(json),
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
            Found::Way => self.set_way(json),
        }
    }

    fn put_page(self: Pin<&mut Self>, property: Page, json: QString) {
        match property {
            Page::Playlists | Page::Playlist | Page::Suggestions => {
                self.put_lists(property, json);
            }
            Page::Rules => self.set_rules(json),
            Page::Picks => self.set_picks(json),
            Page::Lately => self.set_lately(json),
            Page::Later => self.set_later(json),
            Page::LaterIds => self.set_later_ids(json),
            Page::Unheard => self.set_unheard(json),
            Page::Heard | Page::OnDay | Page::Diary => self.put_heard(property, json),
            Page::Lyrics => self.set_lyrics(json),
            Page::Wave | Page::WaveFine | Page::Grid => self.put_shape(property, json),
            Page::AlbumNotes => self.set_album_notes(json),
            Page::Stations
            | Page::Radios
            | Page::Places
            | Page::Place
            | Page::PlaceHits
            | Page::Kept => {
                self.put_dial(property, json);
            }
            Page::Outputs => self.set_outputs(json),
            Page::Headphones => self.set_headphones(json),
        }
    }

    /// What the listening log says.
    fn put_heard(self: Pin<&mut Self>, property: Page, json: QString) {
        match property {
            Page::OnDay => self.set_on_day(json),
            Page::Diary => self.set_diary(json),
            _ => self.set_heard(json),
        }
    }

    fn put_lists(self: Pin<&mut Self>, property: Page, json: QString) {
        match property {
            Page::Playlists => self.set_playlists(json),
            Page::Playlist => self.set_playlist(json),
            Page::Suggestions => self.set_suggestions(json),
            _ => {}
        }
    }

    /// What a song's file says of its loudness and bars.
    fn put_shape(self: Pin<&mut Self>, property: Page, json: QString) {
        match property {
            Page::Wave => self.set_wave(json),
            Page::WaveFine => self.set_wave_fine(json),
            Page::Grid => self.set_grid(json),
            _ => {}
        }
    }

    /// What plays without end: the stations and the internet radios.
    fn put_dial(self: Pin<&mut Self>, property: Page, json: QString) {
        match property {
            Page::Stations => self.set_stations(json),
            Page::Radios => self.set_radios(json),
            Page::Places => self.set_places(json),
            Page::Place => self.set_place(json),
            Page::PlaceHits => self.set_place_hits(json),
            Page::Kept => self.set_kept(json),
            _ => {}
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

/// Puts the activation token where Qt looks for it, in `requestActivate`, which also
/// clears it: on Wayland only with one does the window come to the front.
fn activate_with(token: Option<String>) {
    let Some(token) = token else {
        return;
    };
    // SAFETY: called from `poll` on Qt's main thread, the thread that reads the variable.
    // The one other thread of ours in the window, `link-read`, reads its socket and never
    // the environment.
    unsafe { std::env::set_var(TOKEN_VAR, token) };
}
