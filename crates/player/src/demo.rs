//! The demo library: Studio Weber's music from the demo world (`demo/world.json`, synced
//! from shrippen.github.io). Only for screenshots; never in a package (feature `demo`).
//!
//! It answers what Navidrome and AudioMuse-AI would, from the world's data, and renders an
//! audio file per song from its tempo, key and energy, so every mode can be heard.

mod broadcast;
mod cover;
mod headphones;
mod past;
mod radios;
mod smart;
mod source;
mod synth;
mod world;

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Genre, Hits, InternetRadio, Mark, Markable, Playlist,
    Rules, Song,
};

use crate::catalog::{self, Sound};
use crate::history::{Listen, YearShare};
pub(crate) use broadcast::{Broadcast, is_station};
pub(crate) use headphones::headphones;
pub(crate) use radios::radios;
use world::{Loaded, Track};

const PLAYLIST_LEN: usize = 8;
/// The demo's own smart playlist.
const MOST_PLAYED: &str = "most-played";
const DEMO_SIMILAR: usize = 4;
const DEMO_OWNER: &str = "studio";
const CALM_ENERGY: f32 = 0.4;
const BRIGHT_VALENCE: f32 = 0.6;

/// A playlist the demo makes from its songs: which it takes and in what order.
struct MadePlaylist {
    id: &'static str,
    name: &'static str,
    comment: &'static str,
    readonly: bool,
    takes: fn(&Track) -> bool,
    order: fn(&Track, &Track) -> std::cmp::Ordering,
}

const PLAYLISTS: [MadePlaylist; 3] = [
    MadePlaylist {
        id: "late-night",
        name: "Late night",
        comment: "Quiet songs for the end of the day",
        readonly: false,
        takes: |track| track.energy < CALM_ENERGY,
        order: |a, b| a.energy.total_cmp(&b.energy),
    },
    MadePlaylist {
        id: "bright-morning",
        name: "Bright morning",
        comment: "",
        readonly: false,
        takes: |track| track.valence > BRIGHT_VALENCE,
        order: |a, b| b.valence.total_cmp(&a.valence),
    },
    MadePlaylist {
        id: MOST_PLAYED,
        name: "Most played",
        comment: "Fills itself from the play counts",
        readonly: true,
        takes: |_| true,
        order: |a, b| b.song.play_count.cmp(&a.song.play_count),
    },
];

pub(crate) struct Demo {
    albums: Vec<Album>,
    /// In album order, then track order.
    tracks: Vec<Track>,
    history: Vec<YearShare>,
    notes: HashMap<String, String>,
    /// Hearts and stars given in this run, in order.
    marks: Mutex<HashMap<(Markable, String), Vec<Mark>>>,
    /// Playlists made in this run: id and name.
    made: Mutex<Vec<(String, String)>>,
    /// What this run changed in playlists, by playlist id.
    edits: Mutex<HashMap<String, Edit>>,
    /// The rules of the smart playlists made or changed in this run, by playlist id.
    rules: Mutex<HashMap<String, Rules>>,
}

/// A playlist's changes: its new name, its songs as a whole (once any was added, removed or
/// moved) and whether it is deleted.
#[derive(Default)]
struct Edit {
    name: Option<String>,
    songs: Option<Vec<String>>,
    gone: bool,
}

impl Demo {
    pub(crate) fn load(world: &Path) -> Result<Demo, String> {
        Demo::load_on(world, crate::date::today())
    }

    /// Loads with `today` fixed, in days since 1970-01-01.
    fn load_on(world: &Path, today: i64) -> Result<Demo, String> {
        let Loaded {
            albums,
            tracks,
            history,
            notes,
        } = world::load(world, today)?;
        Ok(Demo {
            albums,
            tracks,
            history,
            notes,
            marks: Mutex::default(),
            made: Mutex::default(),
            edits: Mutex::default(),
            rules: Mutex::default(),
        })
    }

    pub(crate) fn mark(&self, what: Markable, id: &str, mark: Mark) {
        let mut marks = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
        marks.entry((what, id.to_string())).or_default().push(mark);
    }

    /// Lays the marks given in this run over what the world says.
    fn marked(&self, what: Markable, id: &str, starred: &mut bool, rating: &mut u8) {
        let marks = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
        for mark in marks.get(&(what, id.to_string())).into_iter().flatten() {
            match mark {
                Mark::Starred => *starred = true,
                Mark::Unstarred => *starred = false,
                Mark::Rated(stars) => *rating = *stars,
            }
        }
    }

    fn song_now(&self, song: &Song) -> Song {
        let mut now = song.clone();
        self.marked(Markable::Song, &song.id, &mut now.starred, &mut now.rating);
        now
    }

    fn album_now(&self, album: &Album) -> Album {
        let mut now = album.clone();
        self.marked(
            Markable::Album,
            &album.id,
            &mut now.starred,
            &mut now.rating,
        );
        now
    }

    pub(crate) fn song(&self, id: &str) -> Option<Song> {
        self.track(id).map(|track| self.song_now(&track.song))
    }

    /// Everything, up to `size` of each kind from the places `from` on.
    pub(crate) fn listing(&self, size: usize, from: [usize; 3]) -> Hits {
        let [songs, albums, artists] = from;
        let tracks = self.tracks.iter().skip(songs).take(size);
        Hits {
            songs: tracks.map(|track| self.song_now(&track.song)).collect(),
            albums: self
                .albums
                .iter()
                .skip(albums)
                .take(size)
                .map(|album| self.album_now(album))
                .collect(),
            artists: self.artists().skip(artists).take(size).collect(),
        }
    }

    /// Songs by title, artist or album, albums by name or artist, artists by name.
    pub(crate) fn search(&self, query: &str, limit: usize) -> Hits {
        let query = query.to_lowercase();
        let hit = |text: &str| text.to_lowercase().contains(&query);
        let songs = self.tracks.iter().map(|track| &track.song);
        let albums = self.albums.iter();
        Hits {
            songs: songs
                .filter(|song| hit(&song.title) || hit(&song.artist) || hit(&song.album))
                .take(limit)
                .map(|song| self.song_now(song))
                .collect(),
            albums: albums
                .filter(|album| hit(&album.name) || hit(&album.artist))
                .take(limit)
                .map(|album| self.album_now(album))
                .collect(),
            artists: self
                .artists()
                .filter(|artist| hit(&artist.name))
                .take(limit)
                .collect(),
        }
    }

    /// Every artist of the albums once, with their name as id.
    fn artists(&self) -> impl Iterator<Item = Artist> + '_ {
        let names: BTreeSet<&str> = self.albums.iter().map(|album| &*album.artist).collect();
        names
            .into_iter()
            .filter_map(|name| Some(self.artist(name)?.0))
    }

    pub(crate) fn artist(&self, id: &str) -> Option<(Artist, Vec<Album>)> {
        let of = |album: &&Album| album.artist_id == id;
        let albums = self.albums.iter().filter(of);
        let albums: Vec<Album> = albums.map(|album| self.album_now(album)).collect();
        let first = albums.first()?;
        let mut artist = Artist {
            id: id.to_string(),
            name: first.artist.clone(),
            album_count: albums.len() as u32,
            cover: first.cover.clone(),
            starred: false,
            rating: 0,
        };
        let (starred, rating) = (&mut artist.starred, &mut artist.rating);
        self.marked(Markable::Artist, id, starred, rating);
        Some((artist, albums))
    }

    /// The notes the world writes on an album, "" if none.
    pub(crate) fn album_notes(&self, id: &str) -> Option<String> {
        self.notes.get(id).cloned()
    }

    /// A made-up biography; the other artists of the world as the similar ones.
    pub(crate) fn artist_info(&self, id: &str) -> Option<ArtistInfo> {
        let (artist, _) = self.artist(id)?;
        let similar = self.artists().filter(|other| other.id != id);

        Some(ArtistInfo {
            biography: format!(
                "{} is an artist of the demo world. The biography is made up, like the songs: \
                 it only shows where a real one would stand.",
                artist.name
            ),
            similar: similar.take(DEMO_SIMILAR).collect(),
        })
    }

    /// The first `count` songs of the artist called `name`.
    pub(crate) fn top_songs(&self, name: &str, count: usize) -> Vec<Song> {
        let songs = self.tracks.iter().map(|track| &track.song);

        songs
            .filter(|song| song.artist == name)
            .take(count)
            .map(|song| self.song_now(song))
            .collect()
    }

    /// Three playlists made of the world's songs: calm, bright and (smart, read-only) the
    /// most played.
    pub(crate) fn playlists(&self) -> Vec<Playlist> {
        let mut ids: Vec<String> = PLAYLISTS.iter().map(|made| made.id.to_string()).collect();
        // The lock is let go before `playlist` takes it again.
        let made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        ids.extend(made.iter().map(|(id, _)| id.clone()));
        drop(made);

        ids.iter()
            .filter_map(|id| self.playlist(id))
            .map(|(playlist, _)| playlist)
            .collect()
    }

    pub(crate) fn playlist(&self, id: &str) -> Option<(Playlist, Vec<Song>)> {
        let edit = {
            let edits = self.edits.lock().unwrap_or_else(PoisonError::into_inner);
            edits
                .get(id)
                .map(|edit| (edit.gone, edit.name.clone(), edit.songs.clone()))
        };
        if matches!(edit, Some((true, _, _))) {
            return None;
        }
        let (name, comment, readonly, mut songs) = match PLAYLISTS.iter().find(|m| m.id == id) {
            Some(made) => (
                made.name.to_string(),
                made.comment,
                made.readonly,
                self.made_songs(made),
            ),
            None => {
                let made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
                let (_, name) = made.iter().find(|(made_id, _)| made_id == id)?;
                (name.clone(), "", false, Vec::new())
            }
        };
        let name = match &edit {
            Some((_, Some(renamed), _)) => renamed.clone(),
            _ => name,
        };
        if let Some((_, _, Some(ids))) = &edit {
            songs = ids
                .iter()
                .filter_map(|song_id| self.song(song_id))
                .collect();
        }
        let (readonly, songs) = match self.rules_of(id) {
            Some(rules) => (true, self.matching(&rules)),
            None => (readonly, songs),
        };
        let playlist = Playlist {
            id: id.to_string(),
            name,
            comment: comment.to_string(),
            owner: DEMO_OWNER.to_string(),
            song_count: songs.len() as u32,
            duration_s: songs.iter().map(|song| song.duration_s).sum(),
            cover: songs.first().and_then(|song| song.cover.clone()),
            readonly,
        };
        Some((playlist, songs))
    }

    /// The songs a rule-made playlist takes.
    fn made_songs(&self, made: &MadePlaylist) -> Vec<Song> {
        let mut tracks: Vec<&Track> = self.tracks.iter().filter(|t| (made.takes)(t)).collect();
        tracks.sort_by(|a, b| (made.order)(a, b).then_with(|| a.song.id.cmp(&b.song.id)));

        tracks
            .into_iter()
            .take(PLAYLIST_LEN)
            .map(|track| self.song_now(&track.song))
            .collect()
    }

    /// Makes a playlist of `song_ids`; its id is new.
    pub(crate) fn create_playlist(&self, name: &str, song_ids: &[String]) -> Option<Playlist> {
        let id = self.new_list(name);
        self.add_to_playlist(&id, song_ids)?;

        self.playlist(&id).map(|(playlist, _)| playlist)
    }

    /// An empty playlist of this run; its id.
    fn new_list(&self, name: &str) -> String {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        let id = format!("made-{}", made.len() + 1);
        made.push((id.clone(), name.to_string()));

        id
    }

    /// Appends `song_ids` to a playlist; `None` if it is unknown or read-only.
    pub(crate) fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Option<()> {
        self.change_songs(id, |ids| ids.extend(song_ids.iter().cloned()))
    }

    /// Takes the song at `index` out; `None` if there is none, or as `add_to_playlist`.
    pub(crate) fn remove_from_playlist(&self, id: &str, index: usize) -> Option<()> {
        let mut found = false;
        self.change_songs(id, |ids| {
            found = index < ids.len();
            if found {
                ids.remove(index);
            }
        })?;

        found.then_some(())
    }

    /// Writes the songs of a playlist anew; `None` as for `add_to_playlist`.
    pub(crate) fn set_playlist_songs(&self, id: &str, song_ids: &[String]) -> Option<()> {
        self.change_songs(id, |ids| *ids = song_ids.to_vec())
    }

    /// Renames a playlist; `None` if it is unknown or read-only.
    pub(crate) fn rename_playlist(&self, id: &str, name: &str) -> Option<()> {
        self.own(id)?;
        self.keep_name(id, name);

        Some(())
    }

    fn keep_name(&self, id: &str, name: &str) {
        let mut edits = self.edits.lock().unwrap_or_else(PoisonError::into_inner);
        edits.entry(id.to_string()).or_default().name = Some(name.to_string());
    }

    /// Deletes a playlist; `None` if it is unknown or read-only.
    pub(crate) fn delete_playlist(&self, id: &str) -> Option<()> {
        self.own(id)?;
        let mut edits = self.edits.lock().unwrap_or_else(PoisonError::into_inner);
        edits.entry(id.to_string()).or_default().gone = true;

        Some(())
    }

    /// A playlist that may be renamed and deleted: one that takes songs, or a smart one made
    /// in this run. The demo's own smart one stays, as it stands for one from a file.
    fn own(&self, id: &str) -> Option<()> {
        let made = id != MOST_PLAYED && self.rules_of(id).is_some();
        if made && self.playlist(id).is_some() {
            return Some(());
        }

        self.writable(id).map(|_| ())
    }

    /// The song ids of a playlist that may be written.
    fn writable(&self, id: &str) -> Option<Vec<String>> {
        let (playlist, songs) = self.playlist(id)?;
        if playlist.readonly {
            return None;
        }

        Some(songs.into_iter().map(|song| song.id).collect())
    }

    /// Lets `change` edit the song ids of a playlist that may be written.
    fn change_songs(&self, id: &str, change: impl FnOnce(&mut Vec<String>)) -> Option<()> {
        let mut ids = self.writable(id)?;
        change(&mut ids);
        let mut edits = self.edits.lock().unwrap_or_else(PoisonError::into_inner);
        edits.entry(id.to_string()).or_default().songs = Some(ids);

        Some(())
    }

    /// A fixed shuffle: the same songs in the same order on every run.
    pub(crate) fn random(&self, count: usize) -> Vec<Song> {
        let mut tracks: Vec<&Track> = self.tracks.iter().collect();
        tracks.sort_by_key(|track| fnv(&track.song.id));
        tracks
            .into_iter()
            .take(count)
            .map(|track| self.song_now(&track.song))
            .collect()
    }

    pub(crate) fn random_years(&self, count: usize, from: u32, to: u32) -> Vec<Song> {
        let mut songs = self.random(self.tracks.len());
        songs.retain(|song| song.year.is_some_and(|year| (from..=to).contains(&year)));
        songs.truncate(count);
        songs
    }

    pub(crate) fn starred(&self) -> Vec<Song> {
        let songs = self.tracks.iter().map(|track| self.song_now(&track.song));
        songs.filter(|song| song.starred).collect()
    }

    pub(crate) fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Vec<Album> {
        let mut albums: Vec<Album> = self.albums.iter().map(|a| self.album_now(a)).collect();
        match order {
            AlbumOrder::Newest => albums.sort_by_key(|album| std::cmp::Reverse(album.year)),
            AlbumOrder::Recent => albums.sort_by(|a, b| b.played.cmp(&a.played)),
            AlbumOrder::Frequent => albums.sort_by_key(|album| std::cmp::Reverse(album.play_count)),
            AlbumOrder::Random => albums.sort_by_key(|album| fnv(&album.id)),
            AlbumOrder::Starred => {
                albums.retain(|album| album.starred);
                albums.sort_by_key(|album| album.name.to_lowercase());
            }
            AlbumOrder::AlphabeticalByName => albums.sort_by_key(|album| album.name.to_lowercase()),
            AlbumOrder::AlphabeticalByArtist => {
                albums
                    .sort_by_key(|album| (album.artist.to_lowercase(), album.name.to_lowercase()));
            }
            // The person's stars, best first; unrated albums by name.
            AlbumOrder::Highest => albums
                .sort_by_key(|album| (std::cmp::Reverse(album.rating), album.name.to_lowercase())),
            // Like the server: the later year first means newest first.
            AlbumOrder::Years(from, to) => {
                let (low, high) = (from.min(to), from.max(to));
                albums.retain(|album| album.year.is_some_and(|year| (low..=high).contains(&year)));
                albums.sort_by_key(|album| album.year);
                if from > to {
                    albums.reverse();
                }
            }
            AlbumOrder::Genre(name) => {
                let is = |album: &Album| {
                    album
                        .genre
                        .as_ref()
                        .is_some_and(|g| g.eq_ignore_ascii_case(&name))
                };
                albums.retain(is);
                albums.sort_by_key(|album| album.name.to_lowercase());
            }
        }
        albums.into_iter().skip(offset).take(count).collect()
    }

    /// Two made-up stations. `.invalid` never resolves: no one is asked.
    pub(crate) fn internet_radios(&self) -> Vec<InternetRadio> {
        let made = |id: &str, name: &str| InternetRadio {
            id: id.to_string(),
            name: name.to_string(),
            stream_url: format!("{}{id}", broadcast::HOST),
            home_page: None,
            cover: None,
        };
        vec![
            made("harbour-wave", "Harbour Wave"),
            made("night-orchard", "Night Orchard Radio"),
        ]
    }

    /// The genres of the albums by name, with their counts.
    pub(crate) fn genres(&self) -> Vec<Genre> {
        let mut found: std::collections::BTreeMap<&str, Genre> = std::collections::BTreeMap::new();
        for album in &self.albums {
            let Some(name) = album.genre.as_deref() else {
                continue;
            };
            let genre = found.entry(name).or_insert_with(|| Genre {
                name: name.to_string(),
                ..Genre::default()
            });
            genre.album_count += 1;
            genre.song_count += album.song_count;
        }
        found.into_values().collect()
    }

    pub(crate) fn album(&self, id: &str) -> Option<(Album, Vec<Song>)> {
        let album = self.albums.iter().find(|album| album.id == id)?;
        let songs = self
            .tracks
            .iter()
            .filter(|track| track.song.album_id == id)
            .map(|track| self.song_now(&track.song))
            .collect();
        Some((self.album_now(album), songs))
    }

    /// The songs nearest in energy and valence, nearest first.
    pub(crate) fn similar(&self, id: &str, count: usize) -> Vec<Neighbour> {
        let Some(from) = self.track(id) else {
            return Vec::new();
        };
        let mut near: Vec<Neighbour> = self
            .tracks
            .iter()
            .filter(|track| track.song.id != id)
            .map(|track| Neighbour {
                id: track.song.id.clone(),
                distance: (track.energy - from.energy).hypot(track.valence - from.valence),
            })
            .collect();
        near.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        near.truncate(count);
        near
    }

    /// Songs whose mood and sound words the text's words hit, most hits first.
    pub(crate) fn describe(&self, text: &str, count: usize) -> Vec<Song> {
        let text = text.to_lowercase();
        let wanted: Vec<&str> = text
            .split(|c: char| !c.is_alphanumeric() && c != '-')
            .filter(|word| !word.is_empty())
            .collect();

        let mut hits: Vec<(usize, &Track)> = self
            .tracks
            .iter()
            .map(|track| {
                let hits = wanted
                    .iter()
                    .filter(|word| track.words.iter().any(|own| own == *word))
                    .count();
                (hits, track)
            })
            .filter(|(hits, _)| *hits > 0)
            .collect();
        hits.sort_by_key(|(hits, _)| std::cmp::Reverse(*hits));
        hits.into_iter()
            .take(count)
            .map(|(_, track)| self.song_now(&track.song))
            .collect()
    }

    /// The catalog's bridge on the demo's points; `from` is left out, `to` ends it.
    pub(crate) fn path(&self, from: &str, to: &str, steps: usize) -> Vec<Song> {
        let sounds: Vec<Sound> = self.tracks.iter().map(sound).collect();
        let find = |id: &str| sounds.iter().find(|sound| sound.song.id == id);
        let (Some(from), Some(to)) = (find(from), find(to)) else {
            return Vec::new();
        };
        catalog::bridge(&sounds, from, to, steps)
            .into_iter()
            .skip(1)
            .map(|sound| sound.song)
            .collect()
    }

    /// A stand-in for a way of a server's plugin: from `from` to `to` over songs whose play
    /// counts step from the one's to the other's.
    pub(crate) fn server_path(&self, from: &str, to: &str, count: usize) -> Vec<Song> {
        let (Some(first), Some(last)) = (self.track(from), self.track(to)) else {
            return Vec::new();
        };
        let plays = |track: &Track| i64::from(track.song.play_count);
        let (start, end) = (plays(first), plays(last));
        let steps = count.saturating_sub(1).max(1) as i64;

        let mut way = vec![&first.song];
        for step in 1..steps {
            let wanted = start + (end - start) * step / steps;
            let free = self.tracks.iter().filter(|track| {
                let id = &track.song.id;
                id != to && way.iter().all(|song| &song.id != id)
            });
            let next = free.min_by_key(|track| (plays(track) - wanted).abs());
            way.extend(next.map(|track| &track.song));
        }
        way.push(&last.song);

        way.into_iter().map(|song| self.song_now(song)).collect()
    }

    pub(crate) fn scores(&self, ids: &[String]) -> Vec<Score> {
        ids.iter()
            .filter_map(|id| self.track(id))
            .map(|track| Score {
                id: track.song.id.clone(),
                tempo: track.song.bpm.map(|bpm| bpm as f32),
                energy: Some(track.energy),
                key: Some(track.key.clone()),
                scale: Some(track.scale.clone()),
                moods: track.moods.clone(),
                genres: vec![(track.genre.clone(), 1.0)],
            })
            .collect()
    }

    pub(crate) fn history(&self) -> Vec<YearShare> {
        self.history.clone()
    }

    /// The past up to `today` song by song, for "Looking back".
    pub(crate) fn listens(&self, today: i64) -> Vec<Listen> {
        let songs: Vec<&Song> = self.tracks.iter().map(|track| &track.song).collect();
        past::made(&self.history, &songs, today)
    }

    /// The last 90 days up to `now` (Unix seconds), for the history day by day.
    pub(crate) fn diary(&self, now: i64) -> Vec<Listen> {
        let songs: Vec<&Song> = self.tracks.iter().map(|track| &track.song).collect();
        past::diary(&songs, now)
    }

    /// Writes a WAV for `song` to `to`.
    pub(crate) fn render(&self, song: &Song, to: &Path) -> Result<(), String> {
        let track = self
            .track(&song.id)
            .ok_or_else(|| format!("no such song: {}", song.id))?;
        let spec = synth::Spec {
            bpm: track.song.bpm.unwrap_or_default() as f32,
            key: track.key.clone(),
            scale: track.scale.clone(),
            energy: track.energy,
            seconds: track.song.duration_s,
        };
        synth::write(&spec, to)
    }

    /// Writes the picture of album `id` to `to`: made up from the id alone.
    pub(crate) fn cover(&self, id: &str, size: u32, to: &Path) -> Result<(), String> {
        if !self.albums.iter().any(|album| album.id == id) {
            return Err(format!("no such cover: {id}"));
        }

        cover::write(id, size, to)
    }

    fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|track| track.song.id == id)
    }
}

fn sound(track: &Track) -> Sound {
    Sound {
        song: track.song.clone(),
        energy: track.energy,
        valence: track.valence,
        bpm: track.song.bpm.unwrap_or_default() as f32,
    }
}

/// A fixed, well-spread number for an id, to shuffle without a random source.
fn fnv(text: &str) -> u64 {
    const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    text.bytes().fold(BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests;
