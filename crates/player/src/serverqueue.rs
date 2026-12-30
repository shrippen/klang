//! The queue on the server, one for all the person's devices: what of it is news here and
//! when this one is saved. Decisions only; `runner/sync.rs` does the talking.
//!
//! ```text
//!   another device ──save──▶ server ──look──▶ news? ──▶ "Weiterhören: von handy, 1:05"
//!   here: song, pause, stop, quit ──▶ look, then save (never over news not yet listed)
//! ```
//! What was saved and seen is kept in `serverqueue.yaml` beside `queue.yaml`, in the
//! server's milliseconds: clocks of devices differ.

use std::time::{Duration, Instant};

use klang_navidrome::PlayQueue;
use serde::{Deserialize, Serialize};

use crate::core::Kept;
use crate::date::instant_ms;

/// Saves at most this often; the last version wins.
pub(crate) const SAVE_EVERY: Duration = Duration::from_secs(10);
/// After a failed save the next try waits this long, unless something new is to be saved.
pub(crate) const RETRY_EVERY: Duration = Duration::from_secs(300);
/// A window that comes looks at most this often.
pub(crate) const LOOK_EVERY: Duration = Duration::from_secs(60);
/// Places closer than this are the same.
const SAME_PLACE_S: f64 = 5.0;
const MS_PER_S: i64 = 1000;
/// klang names itself "klang (device)" when it saves; see `Client::save_play_queue`.
const OWN_NAME: (&str, &str) = ("klang (", ")");
/// Where Linux keeps the machine's name.
const HOSTNAME_FILE: &str = "/proc/sys/kernel/hostname";
const NAMELESS: &str = "linux";
/// The kept state, beside the queue's file.
pub(crate) const STATE_FILE: &str = "serverqueue.yaml";

/// What this device remembers of the server's queue.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub(crate) struct State {
    /// The server's time of the own last save.
    #[serde(rename = "saved-ms")]
    pub(crate) saved: Option<i64>,
    /// The server's time of the last version of another device dealt with.
    #[serde(rename = "seen-ms")]
    pub(crate) seen: Option<i64>,
}

/// What a look at the server found.
#[derive(Debug, PartialEq)]
pub(crate) enum News {
    Nothing,
    /// Nothing to list, but not to be looked at again: empty, or as here.
    Skip(i64),
    /// To be listed under "Weiterhören", with the server's time of it.
    Offer(Box<Kept>, i64),
}

/// What the server holds of a saved queue: songs, song, second.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Stamp {
    pub(crate) ids: Vec<String>,
    pub(crate) current: Option<String>,
    /// Whole seconds: less is no news.
    pub(crate) second: u64,
}

/// Whether the queue is heard: not paused, stopped or kept silent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Sound {
    On,
    Off,
}

/// The part of the queue whose change is worth a save.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Mark {
    ids: Vec<String>,
    at: Option<usize>,
    /// Paused, stopped or at its end.
    silent: bool,
}

/// This machine's name, as the server is told it.
pub(crate) fn device() -> String {
    let name = std::fs::read_to_string(HOSTNAME_FILE).unwrap_or_default();
    match name.trim() {
        "" => NAMELESS.to_string(),
        name => name.to_string(),
    }
}

/// The server's time of `queue`, if `device` saved it.
pub(crate) fn own_time(queue: &PlayQueue, device: &str) -> Option<i64> {
    let own = origin(&queue.changed_by) == device && queue.changed_by.starts_with(OWN_NAME.0);
    own.then(|| instant_ms(&queue.changed)).flatten()
}

/// The device in "klang (device)", else the program's whole name.
fn origin(changed_by: &str) -> &str {
    let inner = changed_by.strip_prefix(OWN_NAME.0);
    let inner = inner.and_then(|rest| rest.strip_suffix(OWN_NAME.1));
    inner.unwrap_or(changed_by)
}

/// Whether what the server holds is news on `device`, where `local` is the queue. Newer
/// means saved after the own last save; before the first one all is, else that save would
/// wipe a queue never listed here.
pub(crate) fn news(state: &State, found: Option<PlayQueue>, local: &Kept, device: &str) -> News {
    let Some(found) = found else {
        return News::Nothing;
    };
    let Some(changed) = instant_ms(&found.changed) else {
        return News::Nothing;
    };
    let known = state.saved.max(state.seen);
    if own_time(&found, device).is_some() || known.is_some_and(|known| changed <= known) {
        return News::Nothing;
    }

    let current = found.current.as_ref();
    let at = found
        .songs
        .iter()
        .position(|song| Some(&song.id) == current);
    let at = at.unwrap_or(0);
    let kept = Kept {
        at: Some(at),
        position_s: found.position_s,
        first: Some(at),
        from: Some(origin(&found.changed_by).to_string()),
        changed: Some(changed / MS_PER_S),
        songs: found.songs,
        ..Kept::default()
    };
    if kept.songs.is_empty() || as_here(&kept, local) {
        return News::Skip(changed);
    }

    News::Offer(Box::new(kept), changed)
}

fn as_here(one: &Kept, other: &Kept) -> bool {
    let ids = |kept: &Kept| Stamp::of(kept).ids;
    let near = (one.position_s - other.position_s).abs() <= SAME_PLACE_S;
    one.at == other.at && near && ids(one) == ids(other)
}

impl Stamp {
    pub(crate) fn of(kept: &Kept) -> Stamp {
        let current = kept.at.and_then(|at| kept.songs.get(at));
        Stamp {
            ids: kept.songs.iter().map(|song| song.id.clone()).collect(),
            current: current.map(|song| song.id.clone()),
            second: kept.position_s as u64,
        }
    }
}

impl Mark {
    pub(crate) fn of(kept: &Kept, sound: Sound) -> Mark {
        Mark {
            ids: Stamp::of(kept).ids,
            at: kept.at,
            silent: sound == Sound::Off || kept.ended,
        }
    }

    /// Whether going from `before` to this is to be saved.
    pub(crate) fn moved(&self, before: &Mark) -> bool {
        let song = self.at != before.at || self.ids != before.ids;
        song || (self.silent && !before.silent)
    }
}

/// Whether `every` has passed since `last`.
pub(crate) fn due(last: Option<Instant>, every: Duration, now: Instant) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= every)
}

#[cfg(test)]
mod tests;
