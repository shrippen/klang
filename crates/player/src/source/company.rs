//! The DJ's question to the servers, and how the real ones answer it.
//!
//! ```text
//!   Wish::ask ─┬─ Company ─▶ Navidrome's plugins, else AudioMuse-AI
//!              ├─ Sound ───▶ AudioMuse-AI
//!              ├─ Artist ──▶ Navidrome: the artist's albums, else its search
//!              └─ Way ─────▶ AudioMuse-AI's path, else Navidrome's sonic path
//! ```

use std::time::{Duration, Instant};

use klang_navidrome::Song;

use super::{Servers, am, nd};
use crate::core::{Ask, Take, Wish};
use crate::library::Error;

/// Songs the DJ chooses a guest from.
const COMPANY: usize = 50;
/// Songs AudioMuse-AI named that are asked of Navidrome, one by one: enough to take turns.
const LOOKUPS: usize = 10;
/// The most of them where few fit, such as of one time.
const LOOKUPS_MOST: usize = 30;
/// Albums of an artist looked through for one song.
const ARTIST_ALBUMS: usize = 10;
/// Steps of the way whose middle a bridge takes.
const BRIDGE_STEPS: usize = 6;

/// The DJ's question to the servers.
pub(crate) struct Search<'a> {
    pub(crate) wish: &'a Wish,
    /// In days since 1970.
    pub(crate) day: i64,
    /// No request goes on after this.
    pub(crate) until: Instant,
    /// Whether the answer is still wanted.
    pub(crate) wanted: &'a dyn Fn() -> bool,
}

impl Search<'_> {
    /// The time left for the next request; none once unwanted or too late.
    pub(crate) fn left(&self) -> Option<Duration> {
        let left = self.until.saturating_duration_since(Instant::now());
        (!left.is_zero() && (self.wanted)()).then_some(left)
    }

    /// Songs to ask for.
    #[cfg(feature = "demo")]
    pub(crate) fn most(&self) -> usize {
        COMPANY
    }

    /// Songs a way between two may have.
    #[cfg(feature = "demo")]
    pub(crate) fn steps(&self) -> usize {
        BRIDGE_STEPS
    }

    fn fits(&self, song: &Song) -> bool {
        self.wish.why(song, self.day).is_some()
    }

    /// Whether the songs `found` by `asked` requests will do.
    fn enough(&self, found: &[Song], asked: usize) -> bool {
        if self.wish.pick() == Take::Turns {
            return asked >= LOOKUPS;
        }
        self.wish.filled(found, self.day) || asked >= LOOKUPS_MOST
    }
}

impl Servers {
    /// What the servers give for `search`, all of it within the search's time.
    pub(super) fn brought(&self, search: &Search) -> Result<Vec<Song>, Error> {
        match search.wish.ask() {
            Ask::Company => self.heard_with(search),
            Ask::Sound => self.sounding(search),
            Ask::Artist(name) => self.by_artist(search, &name),
            Ask::Way(to) => self.on_the_way(search, &to),
            Ask::Nothing => Ok(Vec::new()),
        }
    }

    /// Navidrome asks its plugins (what is heard together); AudioMuse-AI by sound where
    /// that holds nothing fit.
    fn heard_with(&self, search: &Search) -> Result<Vec<Song>, Error> {
        let Some(left) = search.left() else {
            return Ok(Vec::new());
        };
        let asked = self.navidrome.within(left);
        let listed = asked
            .similar_songs(&search.wish.like.id, COMPANY)
            .map_err(nd);
        let fit = |songs: &Vec<Song>| songs.iter().any(|song| search.fits(song));
        if listed.as_ref().is_ok_and(fit) || self.audiomuse.is_none() {
            return listed;
        }
        if search.left().is_none() {
            return listed;
        }

        self.sounding(search)
    }

    /// AudioMuse-AI's nearest, each looked up at Navidrome; none without it.
    fn sounding(&self, search: &Search) -> Result<Vec<Song>, Error> {
        let (Some(muse), Some(left)) = (self.audiomuse.as_ref(), search.left()) else {
            return Ok(Vec::new());
        };
        let near = muse
            .within(left)
            .similar(&search.wish.like.id, COMPANY)
            .map_err(am)?;
        // Each song is a request of its own: none for those already known, and only a few.
        let new = near.iter().filter(|near| !search.wish.knows(&near.id));
        let mut found = Vec::new();
        for (asked, near) in new.enumerate() {
            let Some(left) = search.left().filter(|_| !search.enough(&found, asked)) else {
                break;
            };
            found.extend(self.navidrome.within(left).song(&near.id).ok());
        }

        Ok(found)
    }

    /// By the artist's id where the song has one: a search for "Air" finds many others.
    /// The search by name where their albums give nothing fit.
    fn by_artist(&self, search: &Search, name: &str) -> Result<Vec<Song>, Error> {
        let artist = search.wish.like.artists.first();
        if let Some(artist) = artist.filter(|artist| !artist.id.is_empty()) {
            match self.on_albums(search, &artist.id) {
                Ok(songs) if songs.iter().any(|song| search.fits(song)) => return Ok(songs),
                Ok(_) => {}
                Err(why) => log::warn!("DJ: the artist's albums: {why}"),
            }
        }

        let Some(left) = search.left().filter(|_| !name.is_empty()) else {
            return Ok(Vec::new());
        };
        let hits = self.navidrome.within(left).search(name, COMPANY);

        Ok(hits.map_err(nd)?.songs)
    }

    /// The songs of the artist's albums, album by album until a visit is filled.
    fn on_albums(&self, search: &Search, artist: &str) -> Result<Vec<Song>, Error> {
        let Some(left) = search.left() else {
            return Ok(Vec::new());
        };
        let (_, albums) = self.navidrome.within(left).artist(artist).map_err(nd)?;

        let mut found = Vec::new();
        for album in albums.iter().take(ARTIST_ALBUMS) {
            let wanted = |_: &Duration| !search.wish.filled(&found, search.day);
            let Some(left) = search.left().filter(wanted) else {
                break;
            };
            let (_, songs) = self.navidrome.within(left).album(&album.id).map_err(nd)?;
            found.extend(songs);
        }

        Ok(found)
    }

    /// The songs on AudioMuse-AI's path to `to`; without it or a way of its, Navidrome's
    /// sonic path (which needs a plugin there).
    fn on_the_way(&self, search: &Search, to: &str) -> Result<Vec<Song>, Error> {
        let from = &search.wish.like.id;
        if let Some(muse) = self.audiomuse.as_ref() {
            // The time is for all of the way's requests together.
            let ids = muse.path_while(from, to, BRIDGE_STEPS, &|| search.left());
            let ids = ids.unwrap_or_else(|why| {
                // An overtaken question is not carried on: that is no fault to tell.
                if (search.wanted)() {
                    log::warn!("DJ: no way from AudioMuse-AI: {why}");
                }
                Vec::new()
            });
            let mut found = Vec::new();
            for id in ids.iter().filter(|id| id.as_str() != to) {
                let Some(left) = search.left() else {
                    break;
                };
                found.extend(self.navidrome.within(left).song(id).ok());
            }
            if !found.is_empty() {
                return Ok(found);
            }
        }

        let Some(left) = search.left() else {
            return Ok(Vec::new());
        };
        let asked = self.navidrome.within(left);
        asked.sonic_path(from, to, BRIDGE_STEPS).map_err(nd)
    }
}
