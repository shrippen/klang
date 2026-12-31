//! The note a replaced klangd leaves beside the socket for the next one, so the music goes
//! on. Read once: whoever finds it deletes it.
//!
//! ```yaml
//! playing: true
//! sleep: !left 540.0   # or: off, song-end
//! ```

use std::fs::Metadata;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_norway::Value;

/// An older note would start music long after anybody expects it.
const FRESH: Duration = Duration::from_secs(30);

#[cfg(test)]
mod tests;

/// It goes from one version to the next: these names stay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub(crate) struct Note {
    /// A song was heard.
    pub(crate) playing: bool,
    pub(crate) sleep: Timer,
    /// The internet radio heard, by its id: never its address.
    #[serde(rename = "on-air", skip_serializing_if = "Option::is_none")]
    pub(crate) on_air: Option<String>,
}

/// A note as found, its values not yet read: another version may have written it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Written {
    playing: Value,
    sleep: Option<Value>,
    #[serde(rename = "on-air")]
    on_air: Option<Value>,
}

impl From<Written> for Note {
    fn from(written: Written) -> Note {
        // None: not there. Some(None): there, but this klang cannot read it.
        let sleep = written.sleep.map(read_as::<Timer>);
        let on_air = written.on_air.map(read_as::<String>);

        // Other music than before, or music without its end, does not start by itself.
        let doubtful = matches!(sleep, Some(None)) || matches!(on_air, Some(None));
        Note {
            playing: !doubtful && read_as(written.playing).unwrap_or(false),
            sleep: sleep.flatten().unwrap_or(Timer::Off),
            on_air: on_air.flatten().filter(|_| !doubtful),
        }
    }
}

/// `value` as a `T`, also one with a YAML tag.
fn read_as<T: DeserializeOwned>(value: Value) -> Option<T> {
    serde_norway::from_value(value).ok()
}

/// The sleep timer as it stood.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Timer {
    Off,
    /// Seconds until the fade begins.
    Left(f64),
    SongEnd,
}

/// Writes `note` whole or not at all. One that cannot be written costs only the music.
pub(crate) fn leave(path: &Path, note: &Note) {
    if let Err(why) = put(path, note) {
        log::warn!("the note {}: {why}", path.display());
    }
}

fn put(path: &Path, note: &Note) -> io::Result<()> {
    let text = serde_norway::to_string(note).map_err(io::Error::other)?;
    klang_player::write_private(path, &text)
}

/// The note at `path`, which is deleted in any case. None: there is none that counts.
pub(crate) fn take(path: &Path) -> Option<Note> {
    // Of a link itself, not of where it leads.
    let found = std::fs::symlink_metadata(path).ok()?;
    let note = read(path, &found);
    if let Err(why) = std::fs::remove_file(path) {
        log::warn!("removing the note {}: {why}", path.display());
    }
    note.inspect_err(|why| log::warn!("the note {}: {why}", path.display()))
        .ok()
}

/// A plain file of this user, written just now.
fn read(path: &Path, found: &Metadata) -> io::Result<Note> {
    let refused = |why| Err(io::Error::new(ErrorKind::InvalidData, why));
    // The process's own folder belongs to the user it runs as.
    let user = std::fs::metadata("/proc/self")?.uid();
    if !found.is_file() || found.uid() != user {
        return refused("not a plain file of this user");
    }
    // A time ahead of the clock counts as old.
    if found.modified()?.elapsed().map_or(true, |age| age >= FRESH) {
        return refused("too old");
    }
    let text = std::fs::read_to_string(path)?;
    serde_norway::from_str(&text).map_err(io::Error::other)
}
