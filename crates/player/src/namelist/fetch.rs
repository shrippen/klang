//! The whole list from the server: page after page, a failed one asked again.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use klang_navidrome::{Album, Artist, Hits, Song};
use serde::Serialize;
use serde_json::Value;
use serde_json::value::RawValue;

use super::{File, Listed, now_s};
use crate::source::{NoNames, Source};

/// Songs, albums and artists asked for in one request.
const PAGE: usize = 500;
/// Of each kind no more are kept: a server that never ends must not fill the memory.
const MOST: usize = 500_000;
/// Waited before a failed page is asked again: a busy server, a short loss of the network.
#[cfg(not(test))]
const RETRY_PAUSES: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
#[cfg(test)]
const RETRY_PAUSES: [Duration; 3] = [Duration::from_millis(10); 3];
/// A wait looks this often whether it is still wanted.
const LOOK: Duration = Duration::from_millis(100);

/// Every page, one after the other.
pub(super) fn fetch(
    source: &dyn Source,
    song_count: Option<u64>,
    wanted: &dyn Fn() -> bool,
) -> Result<File<Vec<Box<RawValue>>>, NoNames> {
    let mut songs = Gathered::default();
    let mut albums = Gathered::default();
    let mut artists = Gathered::default();
    loop {
        let at = [songs.asked, albums.asked, artists.asked];
        let page = page(source, at, wanted)?;
        let Hits {
            songs: more_songs,
            albums: more_albums,
            artists: more_artists,
        } = page;
        let new = songs.take::<Song>(more_songs)
            + albums.take::<Album>(more_albums)
            + artists.take::<Artist>(more_artists);
        // Nothing new: the end, or a server that knows no offset.
        if new == 0 {
            break;
        }
    }

    Ok(File {
        owner: 0,
        fetched_s: now_s(),
        song_count,
        songs: songs.rows,
        albums: albums.rows,
        artists: artists.rows,
    })
}

fn page(source: &dyn Source, at: [usize; 3], wanted: &dyn Fn() -> bool) -> Result<Hits, NoNames> {
    let mut pauses = RETRY_PAUSES.iter();
    loop {
        if !wanted() {
            return Err(NoNames::Failed("no longer wanted".into()));
        }
        let why = match source.listing(PAGE, at) {
            Ok(page) => return Ok(page),
            Err(NoNames::Refused) => return Err(NoNames::Refused),
            Err(why) => why,
        };
        let Some(pause) = pauses.next() else {
            return Err(why);
        };
        rest(*pause, wanted);
    }
}

/// Waits for `pause`, less if it is no longer wanted.
fn rest(pause: Duration, wanted: &dyn Fn() -> bool) {
    let until = Instant::now() + pause;
    while wanted() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        std::thread::sleep(left.min(LOOK));
    }
}

/// The records of one kind as they come in, each once.
#[derive(Default)]
pub(super) struct Gathered {
    pub(super) rows: Vec<Box<RawValue>>,
    pub(super) ids: HashSet<String>,
    /// Records the server sent so far: the next page begins there.
    asked: usize,
}

impl Gathered {
    /// How many of them were new.
    pub(super) fn take<T: Listed>(&mut self, records: Vec<T>) -> usize {
        self.asked += records.len();
        let before = self.rows.len();
        for record in records {
            if self.rows.len() >= MOST || !self.ids.insert(record.id().to_string()) {
                continue;
            }
            self.rows.extend(row(&record));
        }

        self.rows.len() - before
    }
}

/// A record as it is kept: without what says nothing, to save room.
pub(super) fn row<T: Serialize>(record: &T) -> Option<Box<RawValue>> {
    let mut value = serde_json::to_value(record).ok()?;
    if let Value::Object(fields) = &mut value {
        fields.retain(|_, field| match field {
            Value::Null => false,
            Value::Bool(set) => *set,
            Value::String(text) => !text.is_empty(),
            Value::Array(entries) => !entries.is_empty(),
            _ => true,
        });
    }

    serde_json::value::to_raw_value(&value).ok()
}
