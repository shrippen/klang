//! When each song was heard: `GET /api/scrobble`, Navidrome 0.64 and later. An older server
//! has no such address and answers 404 (`Error::NotFound`). A server with
//! `EnableScrobbleHistory` off still answers, with what it kept before or with nothing.
//!
//! ```text
//!  GET /api/scrobble?from=…&to=…&_start=0&_end=5000&_sort=id&_order=ASC
//!      ◀── [{id, mediaFileId, submissionTime}, …]     the person's own only
//! ```
//! `from` and `to` are Unix seconds, both included (`persistence/scrobble_repository.go`).
//! `_start` and `_end` cut the answer (`deluan/rest`, `controller.go`: offset `_start`, at
//! most `_end - _start` rows). By id, which no later play moves: the pages stay put.

use serde::Deserialize;

use super::{Client, Way};
use crate::error::Error;

const PATH: &str = "/api/scrobble";
/// Rows asked at once: about 450 KB, well below the 1 MiB an answer is read to.
const PAGE: usize = 5000;
/// Pages read at most: a server that ignores `_start` must not be asked for ever.
const PAGES: usize = 40;

/// One play the server counted: which song, and when (Unix seconds).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Scrobbled {
    #[serde(rename = "mediaFileId")]
    pub song_id: String,
    #[serde(rename = "submissionTime")]
    pub at: i64,
}

impl Client {
    /// The plays from `from` to `to` (Unix seconds, both included), in the server's order.
    /// Signs in where that has not happened, as for the rules of playlists.
    pub fn scrobbled(&self, from: i64, to: i64) -> Result<Vec<Scrobbled>, Error> {
        let mut all = Vec::new();
        for page in 0..PAGES {
            let start = page * PAGE;
            let end = start + PAGE;
            let path =
                format!("{PATH}?from={from}&to={to}&_start={start}&_end={end}&_sort=id&_order=ASC");
            let body = self.api(&path, Way::Get)?;
            let rows: Vec<Scrobbled> =
                serde_json::from_slice(&body).map_err(|_| Error::Malformed)?;
            let full = rows.len() >= PAGE;
            all.extend(rows);
            if !full {
                break;
            }
        }

        Ok(all)
    }
}
