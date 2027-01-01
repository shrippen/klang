//! What the session bus hears of the player, and what comes from there (`mpris.rs`, and the
//! symbol in the panel, `panel.rs`): the same commands the everyday player has on its buttons.

use klang_player::{OnAir, Player, Song, Status, Tempo};
use serde_json::json;

use klang_wire::Live;

use super::on_air::heard;
use super::{Core, Update, live};
use crate::mpris::{Mpris, Now, Playing, Track, Wish};
use crate::panel::Panel;

/// The size the everyday player shows, so one picture serves both.
pub(super) const COVER_PIXELS: i32 = 600;
const ENTRY_PATH: &str = "/org/shrippen/klang/entry/";
const VOICE_PATH: &str = "/org/shrippen/klang/voice/";
const RADIO_PATH: &str = "/org/shrippen/klang/radio/";

/// What is named on the bus: the internet radio on, else the song heard, else the one the
/// silent queue waits at.
struct Shown<'a> {
    title: &'a str,
    artist: &'a str,
    album: &'a str,
    cover: Option<&'a str>,
    path: String,
    position_s: f64,
    length_s: f64,
    /// The position the player's seek counts from.
    seek_from_s: f64,
}

/// There is something to seek in: a song heard that is no voice of a mode, or a station
/// held on tape.
fn seekable(status: &Status) -> bool {
    let taped = status.on_air.as_ref().is_some_and(|air| air.tape.is_some());
    taped || (status.song.is_some() && !status.scene)
}

fn of_song(song: &Song, path: String, position_s: f64, length_s: f64) -> Shown<'_> {
    Shown {
        title: &song.title,
        artist: &song.artist,
        album: &song.album,
        cover: song.cover.as_deref(),
        path,
        position_s,
        length_s,
        seek_from_s: 0.0,
    }
}

/// A station has no length. Held on tape, its place is the second of the tape, which only
/// runs forward; the player seeks from the oldest held. Else it is as `position_s` says.
fn of_station(air: &OnAir, position_s: f64) -> Shown<'_> {
    let held = air.tape.as_ref();
    let position_s = held.map_or(position_s, |tape| tape.from_s + tape.held_s - tape.behind_s);
    let title = match air.title.as_str() {
        "" => &air.name,
        title => title,
    };
    Shown {
        title,
        artist: &air.name,
        album: "",
        cover: air.cover.as_deref(),
        path: format!("{RADIO_PATH}{}", hex(&air.id)),
        position_s,
        length_s: 0.0,
        seek_from_s: held.map_or(0.0, |tape| tape.from_s),
    }
}

fn shown(status: &Status) -> Option<Shown<'_>> {
    if let Some(air) = &status.on_air {
        return Some(of_station(air, status.position_s));
    }
    if let Some(air) = waiting_air(status) {
        return Some(of_station(air, 0.0));
    }
    let queue = &status.queue;
    let at = queue.playing();
    let entry = queue.entries().iter().find(|entry| Some(entry.key) == at);
    let Some(song) = &status.song else {
        return entry.map(|entry| {
            let path = format!("{ENTRY_PATH}{}", entry.key);
            let position_s = queue.waits().unwrap_or(0.0);
            of_song(
                &entry.song,
                path,
                position_s,
                f64::from(entry.song.duration_s),
            )
        });
    };

    let entry = entry.filter(|entry| !status.scene && entry.song.id == song.id);
    let path = match entry {
        Some(entry) => format!("{ENTRY_PATH}{}", entry.key),
        // An object path takes no other letters than these.
        None => format!("{VOICE_PATH}{}", hex(&song.id)),
    };
    let length_s = status.length_s.unwrap_or(f64::from(song.duration_s));
    Some(of_song(song, path, status.position_s, length_s))
}

fn hex(id: &str) -> String {
    id.bytes().map(|byte| format!("{byte:02x}")).collect()
}

/// The station under a mode's ambience: it is what play brings.
fn waiting_air(status: &Status) -> Option<&OnAir> {
    status
        .air_waits
        .as_ref()
        .filter(|_| status.ambience.is_some())
}

/// `cover` gives the picture's URL, "" while there is none.
pub(super) fn now(status: &Status, volume: f64, cover: impl FnOnce(&str) -> String) -> Now {
    let shown = shown(status);
    let queue = &status.queue;
    let skips = !status.scene && status.on_air.is_none();
    let on = status.song.is_some() || status.on_air.is_some();
    Now {
        playing: match (on, status.paused) {
            _ if heard(status) => Playing::Yes,
            (true, true) => Playing::Paused,
            _ => Playing::No,
        },
        position_s: shown.as_ref().map_or(0.0, |shown| shown.position_s),
        volume,
        rate: status.tempo.map(Tempo::ratio),
        can_play: shown.is_some() || !queue.entries().is_empty(),
        can_skip: skips && queue.playing().is_some(),
        can_seek: seekable(status),
        films: status.head.films(),
        track: shown.map(|shown| Track {
            path: shown.path,
            title: shown.title.to_string(),
            artist: shown.artist.to_string(),
            album: shown.album.to_string(),
            length_s: shown.length_s,
            cover: shown.cover.map_or(String::new(), cover),
        }),
    }
}

/// Where a jump leads, if it is allowed: inside the song, or past its end to the next.
#[derive(Debug, PartialEq)]
enum Leap {
    To(f64),
    Next,
}

fn leap(shown: &Shown, wish: &Wish) -> Option<Leap> {
    match wish {
        Wish::SeekBy(by_s) => {
            let to_s = (shown.position_s + by_s).max(shown.seek_from_s);
            match shown.length_s > 0.0 && to_s > shown.length_s {
                true => Some(Leap::Next),
                false => Some(Leap::To(to_s - shown.seek_from_s)),
            }
        }
        // The spec: another track's, or a place outside, is ignored.
        Wish::SeekTo { track, at_s } => {
            let inside = *at_s >= 0.0 && (shown.length_s <= 0.0 || *at_s <= shown.length_s);
            let to_s = (at_s - shown.seek_from_s).max(0.0);
            (inside && *track == shown.path).then_some(Leap::To(to_s))
        }
        _ => None,
    }
}

/// Whether the play/pause key pauses. An ambience with no music under it pauses too; over
/// waiting music the key brings that.
fn running(status: &Status) -> bool {
    let waits = status.queue.waits().is_some() || status.air_waits.is_some();
    let alone = status.ambience.is_some() && !waits;
    heard(status) || (alone && !status.paused)
}

fn act(player: &Player, wish: &Wish) {
    let status = player.status();
    let running = running(&status);
    match wish {
        Wish::Play => player.resume(),
        Wish::PlayPause if !running => player.resume(),
        Wish::Pause | Wish::PlayPause => player.pause(),
        Wish::Rate(rate) => player.set_tempo(Tempo::of_ratio(*rate)),
        Wish::Next if !status.scene => player.skip(),
        Wish::Back if !status.scene => player.back(),
        Wish::SeekBy(_) | Wish::SeekTo { .. } if seekable(&status) => {
            match shown(&status).and_then(|shown| leap(&shown, wish)) {
                Some(Leap::To(at_s)) => player.seek(at_s),
                Some(Leap::Next) => player.skip(),
                None => {}
            }
        }
        _ => {}
    }
}

impl Core {
    /// What a key means for a station that still loads.
    fn mind(&mut self, wish: &Wish) {
        let status = self.player.as_ref().map(Player::status);
        let runs = status.is_some_and(|status| running(&status));
        match wish {
            // Another song is other music.
            Wish::Next | Wish::Back => self.chose_step(),
            Wish::Pause => self.book.hold(),
            Wish::PlayPause if runs => self.book.hold(),
            Wish::Play | Wish::PlayPause => self.book.release(),
            _ => {}
        }
    }

    pub(super) fn tell_bus(&mut self, status: &Status) {
        if self.mpris.is_none() && self.panel.is_none() {
            return;
        }
        let covers = &mut self.covers;
        let volume = f64::from(self.settings.get().output.volume);
        let now = now(status, volume, |id| covers.ask(id, COVER_PIXELS));
        self.tell_faces(now);
    }

    /// The player is gone, maybe for good: nothing plays and no key does anything.
    pub(super) fn hush_bus(&mut self) {
        self.tell_faces(Now {
            volume: f64::from(self.settings.get().output.volume),
            ..Now::default()
        });
    }

    fn tell_faces(&mut self, now: Now) {
        if let Some(panel) = &mut self.panel {
            panel.tell(&now);
        }
        if let Some(mpris) = &self.mpris {
            mpris.tell(now);
        }
    }

    /// Does what was asked for on the bus since the last time.
    pub(super) fn hear_bus(&mut self) -> Vec<Update> {
        let mut wishes = self.mpris.as_ref().map_or_else(Vec::new, Mpris::wishes);
        wishes.extend(self.panel.as_ref().map_or_else(Vec::new, Panel::wishes));
        let wishes = wishes.into_iter();
        wishes.filter_map(|wish| self.grant(&wish)).collect()
    }

    pub(super) fn grant(&mut self, wish: &Wish) -> Option<Update> {
        match wish {
            Wish::Raise(token, show) => Some(Update::Raise {
                token: token.clone(),
                show: *show,
            }),
            Wish::Quit => Some(Update::Quit),
            Wish::Volume(volume) => {
                let volume = json!(volume.clamp(0.0, 1.0)).to_string();
                let before = self.unsaved.clone();
                let said = self.change("output.volume", &volume);
                // A saved volume takes only its own message away.
                if self.unsaved != before {
                    self.pending.extend(said);
                }
                Some(live(Live::Settings, self.settings_json()))
            }
            Wish::Stop => {
                self.stop();
                None
            }
            _ => {
                self.mind(wish);
                self.with_player(|player| act(player, wish));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
