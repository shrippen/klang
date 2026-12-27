//! What the session bus hears of the player, and what comes from there (`mpris.rs`, and the
//! symbol in the panel, `panel.rs`): the same commands the everyday player has on its buttons.

use klang_player::{Player, Song, Status};
use serde_json::json;

use klang_wire::Live;

use super::{Core, Update, live};
use crate::mpris::{Mpris, Now, Playing, Track, Wish};
use crate::panel::Panel;

/// The size the everyday player shows, so one picture serves both.
pub(super) const COVER_PIXELS: i32 = 600;
const ENTRY_PATH: &str = "/org/shrippen/klang/entry/";
const VOICE_PATH: &str = "/org/shrippen/klang/voice/";

/// The song named on the bus: the one heard, else the one the silent queue waits at.
struct Shown<'a> {
    song: &'a Song,
    path: String,
    position_s: f64,
    length_s: f64,
}

/// There is a song to seek in: one is heard, and it is no voice of a mode.
fn seekable(status: &Status) -> bool {
    status.song.is_some() && !status.scene
}

fn shown(status: &Status) -> Option<Shown<'_>> {
    let queue = &status.queue;
    let at = queue.playing();
    let entry = queue.entries().iter().find(|entry| Some(entry.key) == at);
    let Some(song) = &status.song else {
        return entry.map(|entry| Shown {
            song: &entry.song,
            path: format!("{ENTRY_PATH}{}", entry.key),
            position_s: queue.waits().unwrap_or(0.0),
            length_s: f64::from(entry.song.duration_s),
        });
    };

    let entry = entry.filter(|entry| !status.scene && entry.song.id == song.id);
    Some(Shown {
        song,
        path: match entry {
            Some(entry) => format!("{ENTRY_PATH}{}", entry.key),
            // An object path takes no other letters than these.
            None => format!("{VOICE_PATH}{}", hex(&song.id)),
        },
        position_s: status.position_s,
        length_s: status.length_s.unwrap_or(f64::from(song.duration_s)),
    })
}

fn hex(id: &str) -> String {
    id.bytes().map(|byte| format!("{byte:02x}")).collect()
}

/// `cover` gives the picture's URL, "" while there is none.
pub(super) fn now(status: &Status, volume: f64, cover: impl FnOnce(&str) -> String) -> Now {
    let shown = shown(status);
    let queue = &status.queue;
    let alone = !status.scene;
    Now {
        playing: match (&status.song, status.paused) {
            (None, _) => Playing::No,
            (Some(_), true) => Playing::Paused,
            (Some(_), false) => Playing::Yes,
        },
        position_s: shown.as_ref().map_or(0.0, |shown| shown.position_s),
        volume,
        can_play: shown.is_some() || !queue.entries().is_empty(),
        can_skip: alone && queue.playing().is_some(),
        can_seek: seekable(status),
        track: shown.map(|shown| Track {
            path: shown.path,
            title: shown.song.title.clone(),
            artist: shown.song.artist.clone(),
            album: shown.song.album.clone(),
            length_s: shown.length_s,
            cover: shown.song.cover.as_deref().map_or(String::new(), cover),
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
            let to_s = (shown.position_s + by_s).max(0.0);
            match shown.length_s > 0.0 && to_s > shown.length_s {
                true => Some(Leap::Next),
                false => Some(Leap::To(to_s)),
            }
        }
        // The spec: another track's, or a place outside, is ignored.
        Wish::SeekTo { track, at_s } => {
            let inside = *at_s >= 0.0 && (shown.length_s <= 0.0 || *at_s <= shown.length_s);
            (inside && *track == shown.path).then_some(Leap::To(*at_s))
        }
        _ => None,
    }
}

/// Whether the play/pause key pauses. An ambience with no music under it pauses too; over
/// waiting music the key brings that.
fn running(status: &Status) -> bool {
    let alone = status.ambience.is_some() && status.queue.waits().is_none();
    (status.song.is_some() || alone) && !status.paused
}

fn act(player: &Player, wish: &Wish) {
    let status = player.status();
    let running = running(&status);
    match wish {
        Wish::Play => player.resume(),
        Wish::PlayPause if !running => player.resume(),
        Wish::Pause | Wish::PlayPause => player.pause(),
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
                match self.set_setting("output.volume", &volume) {
                    Ok(()) => Some(live(Live::Settings, self.settings_json())),
                    Err(why) => Some(Update::Trouble(why)),
                }
            }
            Wish::Stop => {
                self.stop();
                None
            }
            _ => {
                self.with_player(|player| act(player, wish));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
