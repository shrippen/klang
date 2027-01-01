//! The demo world as a `Source`: it answers from its data, no server is asked.

use std::path::Path;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, InternetRadio, Lyrics, Mark,
    Markable, PlayQueue, Playlist, Rules, Scrobble, Scrobbled, SmartList, Song,
};

use super::Demo;
use crate::core::Ask;
use crate::history::{Listen, YearShare};
use crate::library::Error;
use crate::source::Search;
use crate::source::{Listed, Miss, NoNames, Source};

impl Source for Demo {
    fn has_audiomuse(&self) -> bool {
        true
    }

    fn song(&self, id: &str) -> Result<Song, Error> {
        Demo::song(self, id).ok_or_else(|| Error::Navidrome("no such song".into()))
    }

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        Ok(Demo::search(self, query, limit))
    }

    fn owner(&self) -> Option<String> {
        Some("demo".into())
    }

    fn listing(&self, size: usize, from: [usize; 3]) -> Result<Hits, NoNames> {
        Ok(Demo::listing(self, size, from))
    }

    fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        Ok(Demo::random(self, count))
    }

    fn random_years(&self, count: usize, from: u32, to: u32) -> Result<Vec<Song>, Error> {
        Ok(Demo::random_years(self, count, from, to))
    }

    fn starred(&self) -> Result<Vec<Song>, Error> {
        Ok(Demo::starred(self))
    }

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error> {
        Ok(Demo::albums(self, order, count, offset))
    }

    fn genres(&self) -> Result<Vec<Genre>, Error> {
        Ok(Demo::genres(self))
    }

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        Demo::album(self, id).ok_or(Error::NotFound)
    }

    fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        Demo::artist(self, id).ok_or(Error::NotFound)
    }

    fn artist_info(&self, id: &str) -> Result<ArtistInfo, Error> {
        Demo::artist_info(self, id).ok_or(Error::NotFound)
    }

    fn album_notes(&self, id: &str) -> Result<String, Error> {
        Demo::album_notes(self, id).ok_or(Error::NotFound)
    }

    fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error> {
        Ok(Demo::top_songs(self, name, count))
    }

    fn internet_radios(&self) -> Result<Vec<InternetRadio>, Error> {
        Ok(Demo::internet_radios(self))
    }

    fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        Ok(Demo::playlists(self))
    }

    fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        Demo::playlist(self, id).ok_or(Error::NotFound)
    }

    fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error> {
        Demo::create_playlist(self, name, song_ids).ok_or(Error::NotFound)
    }

    fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        Demo::add_to_playlist(self, id, song_ids).ok_or(Error::NotFound)
    }

    fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error> {
        Demo::rename_playlist(self, id, name).ok_or(Error::NotFound)
    }

    fn delete_playlist(&self, id: &str) -> Result<(), Error> {
        Demo::delete_playlist(self, id).ok_or(Error::NotFound)
    }

    fn remove_from_playlist(&self, id: &str, index: usize) -> Result<(), Error> {
        Demo::remove_from_playlist(self, id, index).ok_or(Error::NotFound)
    }

    fn set_playlist_songs(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        Demo::set_playlist_songs(self, id, song_ids).ok_or(Error::NotFound)
    }

    fn check_rules_access(&self) -> Result<(), Error> {
        Ok(())
    }

    fn smart_list(&self, id: &str) -> Result<SmartList, Error> {
        Demo::smart_list(self, id).ok_or(Error::NotFound)
    }

    fn create_smart(&self, name: &str, rules: &Rules) -> Result<(), Error> {
        Demo::create_smart(self, name, rules);
        Ok(())
    }

    fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error> {
        Demo::update_smart(self, id, name, rules).ok_or(Error::NotFound)
    }

    /// The demo has no other devices: it keeps no queue.
    fn play_queue(&self) -> Result<Option<PlayQueue>, Error> {
        Ok(None)
    }

    fn save_play_queue(
        &self,
        _song_ids: &[String],
        _current: Option<&str>,
        _position_s: f64,
        _device: &str,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn scrobble_at(&self, _id: &str, _at: i64) -> Result<(), Miss> {
        Ok(())
    }

    fn counted(&self, _id: &str, _at: i64) -> Result<Listed, Miss> {
        Ok(Listed::Untold)
    }

    fn scrobble(&self, _id: &str, _kind: Scrobble) -> Result<(), Error> {
        Ok(())
    }

    fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error> {
        Demo::mark(self, what, id, mark);
        Ok(())
    }

    /// The demo world has no lyrics.
    fn lyrics(&self, _id: &str) -> Result<Lyrics, Error> {
        Ok(Lyrics::default())
    }

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        Ok(Demo::similar(self, id, count))
    }

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        Ok(Demo::describe(self, text, count))
    }

    fn company(&self, search: &Search) -> Result<Vec<Song>, Error> {
        let like = &search.wish.like.id;
        match search.wish.ask() {
            Ask::Company | Ask::Sound => {
                let near = Demo::similar(self, like, search.most());
                Ok(near
                    .iter()
                    .filter_map(|near| Source::song(self, &near.id).ok())
                    .collect())
            }
            Ask::Artist(name) => Ok(Source::search(self, &name, search.most())?.songs),
            Ask::Way(to) => Ok(Demo::path(self, like, &to, search.steps())),
            Ask::Nothing => Ok(Vec::new()),
        }
    }

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        Ok(Demo::path(self, from, to, steps))
    }

    fn server_path(&self, from: &str, to: &str, count: usize) -> Result<Vec<Song>, Error> {
        Ok(Demo::server_path(self, from, to, count))
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        Ok(Demo::scores(self, ids))
    }

    fn plan(&self, _from: &str, _to: &str) -> Result<klang_audiomuse::ServerPlan, Error> {
        Err(Error::NoAudioMuse)
    }

    fn made_history(&self) -> Option<Vec<YearShare>> {
        Some(Demo::history(self))
    }

    /// The made past only, as `history`. Up to the clock's day, not `DEMO_TODAY`: the window
    /// asks for spans by the clock.
    fn made_past(&self) -> Option<Vec<Listen>> {
        Some(Demo::listens(self, crate::date::clock_today()))
    }

    /// The made-up diary as a server would count it: each play as it ended.
    fn scrobbled(&self, from: i64, to: i64) -> Result<Vec<Scrobbled>, Error> {
        let log = Demo::diary(self, crate::date::clock_now());
        let counted = log.into_iter().filter_map(|listen| {
            let at = listen.at? + listen.seconds.round() as i64;
            let song_id = listen.song_id?;
            (from..to)
                .contains(&at)
                .then_some(Scrobbled { song_id, at })
        });
        Ok(counted.collect())
    }

    fn made_diary(&self) -> Option<Vec<Listen>> {
        Some(Demo::diary(self, crate::date::clock_now()))
    }

    /// The demo's files are local: `_delivery` is ignored.
    fn download(
        &self,
        song: &Song,
        _delivery: Delivery,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        self.render(song, to).map_err(Error::Cache)?;
        // Rendered whole: one report at the end.
        let bytes = std::fs::metadata(to).map_err(|why| Error::Cache(why.to_string()))?;
        progress(bytes.len());

        Ok(())
    }

    fn cover(&self, id: &str, size: u32, to: &Path) -> Result<(), Error> {
        Demo::cover(self, id, size, to).map_err(Error::Cache)
    }
}
