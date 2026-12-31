//! Many songs in one request: `GET /api/song?id=a&id=b…`, as Navidrome's web page asks
//! (`persistence/mediafile_repository.go`, filter `id`). Subsonic gives one song per call.
//!
//! An id the server does not have, or the person may not see, is left out of the answer.

use super::SignInFor;
use super::{Client, Way};
use crate::error::Error;
use crate::model::Song;
use crate::wire::RawNativeSong;

const PATH: &str = "/api/song";

impl Client {
    /// The songs of `ids`, in the server's order. The ids go into the address: about 40
    /// bytes each, so ask a few hundred at most. Signs in where that has not happened.
    pub fn songs_by_id(&self, ids: &[&str]) -> Result<Vec<Song>, Error> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut query: Vec<(String, String)> = ids
            .iter()
            .map(|id| ("id".to_string(), id.to_string()))
            .collect();
        query.push(("_start".to_string(), "0".to_string()));
        query.push(("_end".to_string(), ids.len().to_string()));

        let body = self.api(PATH, Way::Find(&query), SignInFor::Plays)?;
        let songs: Vec<RawNativeSong> =
            serde_json::from_slice(&body).map_err(|_| Error::Malformed)?;

        Ok(songs.into_iter().map(Song::from).collect())
    }
}
