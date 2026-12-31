//! The server's playlists: the lists and their songs, and the rules of smart ones. Songs put
//! into them and edits of them are writes in the background that end as a load, so QML learns by
//! `loaded` (kind `toPlaylist`) that they went through or why not.

use std::sync::atomic::Ordering;

use klang_player::{Library, LibraryError, Rules, Song};

use super::{Arrived, Brought, Core, Kind, Loaded, NO_PLAYER, Outcome, Update, tell};

impl Core {
    /// Appends `ids` to the playlist `id`. Returns the id its report carries.
    pub(crate) fn add_to_playlist(&mut self, id: &str, ids: Vec<String>) -> i32 {
        let id = id.to_string();
        self.write(move |library| reported(library.add_to_playlist(&id, &ids)))
    }

    /// Makes a playlist called `name` of `ids`. Returns the id its report carries.
    pub(crate) fn new_playlist(&mut self, name: &str, ids: Vec<String>) -> i32 {
        let name = name.to_string();
        self.write(move |library| reported(library.create_playlist(&name, &ids).map(|_| ())))
    }

    /// Renames the playlist `id`.
    pub(crate) fn rename_playlist(&mut self, id: &str, name: &str) -> i32 {
        let (id, name) = (id.to_string(), name.to_string());
        self.write(move |library| reported(library.rename_playlist(&id, &name)))
    }

    /// Deletes the playlist `id`.
    pub(crate) fn delete_playlist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.write(move |library| reported(library.delete_playlist(&id)))
    }

    /// Takes the song `song` at place `index` out of the playlist `id`.
    pub(crate) fn remove_from_playlist(&mut self, id: &str, index: usize, song: &str) -> i32 {
        let (id, song) = (id.to_string(), song.to_string());
        self.write(move |library| reported(library.remove_from_playlist(&id, index, &song)))
    }

    /// Moves the song `song` of the playlist `id` from place `from` to place `to`.
    pub(crate) fn move_in_playlist(&mut self, id: &str, from: usize, to: usize, song: &str) -> i32 {
        let (id, song) = (id.to_string(), song.to_string());
        self.write(move |library| reported(library.move_in_playlist(&id, from, to, &song)))
    }

    /// The rules of the playlist `id`; without one, of a playlist to be made.
    pub(crate) fn load_rules(&mut self, id: Option<String>) -> i32 {
        let yes = self.settings.get().navidrome.plain_yes();
        self.spawn(Kind::Rules, move |library| {
            library.allow_plain_login(&yes);
            let page = library.rules_page(id.as_deref()).map_err(|e| e.to_string());
            page.map(|page| Brought::rules(id.as_deref().unwrap_or_default(), &page))
        })
    }

    /// Writes `rules` (JSON) and `name` to the playlist `id`, or makes one of them.
    pub(crate) fn save_rules(&mut self, id: Option<String>, name: &str, rules: String) -> i32 {
        let name = name.to_string();
        let yes = self.settings.get().navidrome.plain_yes();
        self.write(move |library| {
            library.allow_plain_login(&yes);
            let rules: Rules = serde_json::from_str(&rules).map_err(|why| why.to_string())?;
            reported(match id {
                Some(id) => library.update_smart(&id, &name, &rules),
                None => library.create_smart(&name, &rules),
            })
        })
    }

    /// Runs `write` at once. Unlike a load it never waits for the player: one that opens
    /// later must not do what the person was told had failed.
    fn write(&mut self, write: impl FnOnce(Library) -> Loaded + Send + 'static) -> i32 {
        let ticket = self.book.ticket(Kind::ToPlaylist);
        let Some(library) = self.library() else {
            let why = self.book.no_player().unwrap_or(NO_PLAYER).to_string();
            self.pending.push(Update::Trouble(why.clone()));
            self.pending
                .push(tell::loaded(ticket, Outcome::Failed(why)));
            return ticket.id;
        };
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let _ = results.send(Arrived::Load(ticket, write(library)));
        });
        ticket.id
    }

    /// The person's playlists, smart ones too.
    pub(crate) fn load_playlists(&mut self) -> i32 {
        self.spawn(Kind::Playlists, move |library| {
            let lists = library.playlists().map(Brought::playlists);
            lists.map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_playlist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Playlist, move |library| {
            let page = library.playlist(&id).map(Brought::playlist);
            page.map_err(|e| e.to_string())
        })
    }
}

/// How many of the songs added last the suggestions go by.
const SEEDS: usize = 5;
/// Neighbours asked per seed: many of them may be in the playlist already.
const PER_SEED: usize = 30;
/// Suggestions brought: the window shows six and moves the next up as one is added.
const POOL: usize = 24;
/// Why a playlist cannot be put in an order.
const NOT_ANALYSED: &str = "AudioMuse-AI knows none of these songs";

impl Core {
    /// Plays the playlist `id` with each song leading into the next; the playlist stays as
    /// it is. Like a radio, only the last choice of music counts.
    pub(crate) fn smooth_playlist(&mut self, id: &str) -> i32 {
        self.book.chosen();
        let id = id.to_string();
        let waited = self.book.smoothing();
        self.spawn(Kind::Smooth, move |library| {
            let wanted = || waited.load(Ordering::Relaxed);
            smoothed(&library, &id, &wanted).map(Brought::smoothed)
        })
    }

    /// Songs that would fit the playlist `id`.
    pub(crate) fn load_suggestions(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Suggestions, move |library| {
            suggestions(&library, &id).map(|songs| Brought::suggestions((id, songs)))
        })
    }
}

fn smoothed(library: &Library, id: &str, wanted: &dyn Fn() -> bool) -> Result<Vec<Song>, String> {
    let (_, songs) = library.playlist(id).map_err(|why| why.to_string())?;
    if songs.is_empty() {
        return Ok(songs);
    }
    let ordered = library
        .smoothed(songs, wanted)
        .map_err(|why| why.to_string())?;
    ordered.ok_or_else(|| NOT_ANALYSED.to_string())
}

/// Neighbours of the songs added last, none that the playlist has. Empty without
/// AudioMuse-AI: the page says that it is missing, nothing went wrong.
fn suggestions(library: &Library, id: &str) -> Result<Vec<Song>, String> {
    if !library.has_audiomuse() {
        return Ok(Vec::new());
    }
    let (_, songs) = library.playlist(id).map_err(|why| why.to_string())?;

    // A seed the analysis does not know only counts as a failure if no seed brings any.
    let mut near = Vec::new();
    let mut failed = None;
    for seed in songs.iter().rev().take(SEEDS) {
        match library.similar(&seed.id, PER_SEED) {
            Ok(found) => near.push(found.into_iter().map(|found| found.id).collect()),
            Err(why) => failed = Some(why.to_string()),
        }
    }
    if let (true, Some(why)) = (near.is_empty(), failed) {
        return Err(why);
    }

    let has: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
    let fresh = by_turns(near, &has);
    Ok(fresh
        .iter()
        .filter_map(|id| library.song(id).ok())
        .collect())
}

/// The nearest of each list in turn, each id once and none of `has`, up to `POOL`.
fn by_turns(lists: Vec<Vec<String>>, has: &[&str]) -> Vec<String> {
    let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
    let mut found: Vec<String> = Vec::new();
    for place in 0..longest {
        for id in lists.iter().filter_map(|list| list.get(place)) {
            if found.len() < POOL && !has.contains(&id.as_str()) && !found.contains(id) {
                found.push(id.clone());
            }
        }
    }
    found
}

fn reported(done: Result<(), LibraryError>) -> Loaded {
    done.map(|()| Brought::added())
        .map_err(|why| why.to_string())
}

#[cfg(all(test, feature = "demo"))]
mod tests {
    use klang_player::KeyStore;

    use super::*;
    use crate::core::Origin;

    /// The flag of an order reaches the asking for scores: lowered, there is no order.
    #[test]
    fn an_order_nobody_waits_for_is_not_worked_out() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
        core.origin = Origin::Demo;
        core.connect();
        let library = core.library().unwrap();
        core.player = None;

        assert!(smoothed(&library, "late-night", &|| false).is_err());
    }
}
