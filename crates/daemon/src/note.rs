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
use serde::{Deserialize, Deserializer, Serialize};

/// An older note would start music long after anybody expects it.
const FRESH: Duration = Duration::from_secs(30);

#[cfg(test)]
mod tests;

/// It goes from one version to the next: these names stay, and a value this klang does not
/// know costs that field alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Note {
    /// A song was heard.
    #[serde(deserialize_with = "lenient")]
    pub(crate) playing: bool,
    #[serde(deserialize_with = "lenient")]
    pub(crate) sleep: Timer,
    /// The internet radio heard, by its id: never its address.
    #[serde(deserialize_with = "lenient", skip_serializing_if = "Option::is_none")]
    pub(crate) on_air: Option<String>,
}

impl Default for Note {
    fn default() -> Self {
        Note {
            playing: false,
            sleep: Timer::Off,
            on_air: None,
        }
    }
}

/// The default for a value that does not read, also one with a YAML tag.
fn lenient<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = serde_norway::Value::deserialize(from)?;
    Ok(serde_norway::from_value(value).unwrap_or_default())
}

/// The sleep timer as it stood.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Timer {
    #[default]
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
