//! Hearts and stars: shown at once, sent to the server in the background one after the
//! other, taken back if it refuses.
//!
//! ```text
//!   set ──▶ shown ── jobs ──▶ one worker ──▶ Library::mark
//!            ▲                                   │
//!            └── known (what the server has) ◀── done
//! ```
//!
//! The pages hold songs, albums and artists as they were when loaded. What was marked since,
//! and what a later load says about it, lies over them by id (the property `marks`).

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};

use klang_player::{Album, Artist, Library, Mark, Markable, Song};
use klang_wire::What;
use serde_json::{Map, Value, json};

use super::{Arrived, Browse, Core, Loaded, Update};

const MAX_STARS: u8 = 5;

/// What one mark replaces: a heart leaves the stars alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Heart,
    Stars,
}

fn part(mark: Mark) -> Part {
    match mark {
        Mark::Starred | Mark::Unstarred => Part::Heart,
        Mark::Rated(_) => Part::Stars,
    }
}

type Key = (String, Part);

#[derive(Debug, Clone, Copy)]
struct Kept {
    /// None: as the pages have it.
    shown: Option<Mark>,
    /// What the server has, as far as it was heard.
    known: Option<Mark>,
    /// Sent and not answered yet.
    open: u32,
    /// The last load asked for when the server answered: later ones know of it.
    since: i32,
}

struct Job {
    library: Library,
    what: Markable,
    id: String,
    mark: Mark,
    round: u32,
}

/// The server's answer to one mark.
pub(super) struct Done {
    id: String,
    mark: Mark,
    round: u32,
    answer: Result<(), String>,
}

/// What a load says of a song, an album or an artist.
#[derive(Clone)]
pub(super) struct Said {
    id: String,
    starred: bool,
    rating: u8,
}

impl From<&Song> for Said {
    fn from(song: &Song) -> Said {
        Said {
            id: song.id.clone(),
            starred: song.starred,
            rating: song.rating,
        }
    }
}

impl From<&Album> for Said {
    fn from(album: &Album) -> Said {
        Said {
            id: album.id.clone(),
            starred: album.starred,
            rating: album.rating,
        }
    }
}

impl From<&Artist> for Said {
    fn from(artist: &Artist) -> Said {
        Said {
            id: artist.id.clone(),
            starred: artist.starred,
            rating: artist.rating,
        }
    }
}

impl Said {
    fn marks(&self) -> [Mark; 2] {
        let heart = match self.starred {
            true => Mark::Starred,
            false => Mark::Unstarred,
        };
        [heart, Mark::Rated(self.rating)]
    }
}

pub(super) struct Marks {
    results: Sender<Arrived>,
    kept: HashMap<Key, Kept>,
    /// Counts the starts: answers of an earlier server are dropped.
    round: u32,
    /// Starts with the first mark.
    jobs: Option<Sender<Job>>,
    changed: bool,
}

impl Marks {
    pub(super) fn new(results: Sender<Arrived>) -> Marks {
        Marks {
            results,
            kept: HashMap::new(),
            round: 0,
            jobs: None,
            changed: false,
        }
    }

    /// A new start, maybe another server: nothing is known of it.
    pub(super) fn reset(&mut self) {
        self.round += 1;
        self.jobs = None;
        self.changed = !self.kept.is_empty();
        self.kept.clear();
    }

    fn set(&mut self, library: Library, what: Markable, id: &str, mark: Mark) {
        let kept = self.kept.entry((id.to_string(), part(mark)));
        let kept = kept.or_insert(Kept {
            shown: None,
            known: None,
            open: 0,
            since: 0,
        });
        kept.shown = Some(mark);
        kept.open += 1;
        self.changed = true;

        let job = Job {
            library,
            what,
            id: id.to_string(),
            mark,
            round: self.round,
        };
        let results = &self.results;
        let jobs = self.jobs.get_or_insert_with(|| worker(results.clone()));
        let _ = jobs.send(job);
    }

    /// The server answered; the words for the person if it refused. `last`: the last load
    /// asked for so far.
    pub(super) fn done(&mut self, done: Done, last: i32) -> Option<Update> {
        if done.round != self.round {
            return None;
        }
        let kept = self.kept.get_mut(&(done.id, part(done.mark)))?;
        kept.open -= 1;
        kept.since = last;
        if done.answer.is_ok() {
            kept.known = Some(done.mark);
        }
        // A later mark is still on its way: that one is shown.
        if kept.open == 0 && kept.shown != kept.known {
            kept.shown = kept.known;
            self.changed = true;
        }
        done.answer.err().map(Update::Trouble)
    }

    /// A load, the `asked`th, brought this: it counts where it was asked for after the last
    /// mark was settled.
    fn heard(&mut self, asked: i32, said: &Said) {
        for mark in said.marks() {
            let Some(kept) = self.kept.get_mut(&(said.id.clone(), part(mark))) else {
                continue;
            };
            if kept.open > 0 || asked <= kept.since {
                continue;
            }
            kept.known = Some(mark);
            if kept.shown != kept.known {
                kept.shown = kept.known;
                self.changed = true;
            }
        }
    }

    pub(super) fn loaded(&mut self, asked: i32, loaded: &Loaded) {
        if self.kept.is_empty() {
            return;
        }
        for said in said(loaded) {
            self.heard(asked, &said);
        }
    }

    /// The song that plays, asked anew: kept whether it was marked or not, for the player's
    /// own copy may be as old as its queue.
    pub(super) fn playing(&mut self, asked: i32, song: &Song) {
        let said = Said::from(song);
        for mark in said.marks() {
            let key = (said.id.clone(), part(mark));
            self.kept.entry(key).or_insert(Kept {
                shown: None,
                known: None,
                open: 0,
                since: 0,
            });
        }
        self.heard(asked, &said);
    }

    /// {id: {starred, rating}} if it changed; what is left out is as the pages have it.
    pub(super) fn take_update(&mut self) -> Option<Update> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        Some(Update::Browse(Browse::Marks(self.json().to_string())))
    }

    fn json(&self) -> Value {
        let mut out = Map::new();
        for ((id, _), kept) in &self.kept {
            let Some(mark) = kept.shown else {
                continue;
            };
            let of = out.entry(id.clone()).or_insert_with(|| json!({}));
            match mark {
                Mark::Starred => of["starred"] = json!(true),
                Mark::Unstarred => of["starred"] = json!(false),
                Mark::Rated(stars) => of["rating"] = json!(stars),
            }
        }
        Value::Object(out)
    }
}

/// One after the other, so the server ends with the last one. Ends with its sender.
fn worker(results: Sender<Arrived>) -> Sender<Job> {
    let (jobs, todo) = channel::<Job>();
    std::thread::spawn(move || {
        for job in todo {
            let answer = job.library.mark(job.what, &job.id, job.mark);
            let _ = results.send(Arrived::Marked(Done {
                id: job.id,
                mark: job.mark,
                round: job.round,
                answer: answer.map_err(|why| why.to_string()),
            }));
        }
    });
    jobs
}

/// Every song, album and artist a load brought from the server. Not the catalog: `load_sounds`
/// fills it with the songs as klang remembers them.
fn said(loaded: &Loaded) -> Vec<Said> {
    let songs = |songs: &[Song]| songs.iter().map(Said::from).collect::<Vec<_>>();
    let albums = |albums: &[Album]| albums.iter().map(Said::from).collect::<Vec<_>>();
    let artists = |artists: &[Artist]| artists.iter().map(Said::from).collect::<Vec<_>>();
    match loaded {
        Loaded::Shelf(Ok(shelf)) => shelf
            .iter()
            .flat_map(|(album, tracks)| [vec![Said::from(album)], songs(tracks)].concat())
            .collect(),
        Loaded::Described(Ok(found)) => songs(found),
        Loaded::Found(Ok(hits)) => [
            songs(&hits.songs),
            albums(&hits.albums),
            artists(&hits.artists),
        ]
        .concat(),
        Loaded::Albums(Ok(list)) | Loaded::Unheard(Ok(list)) => albums(list),
        Loaded::Artist(Ok(page)) => [
            vec![Said::from(&page.artist)],
            albums(&page.albums),
            songs(&page.top),
            artists(&page.info.similar),
        ]
        .concat(),
        Loaded::Picks(Ok(picks)) => picks.iter().map(|(_, album)| Said::from(album)).collect(),
        Loaded::Lately(Ok((heard, added))) => [albums(heard), albums(added)].concat(),
        Loaded::Later(Ok(list)) => albums(list),
        Loaded::Playlist(Ok((_, tracks))) => songs(tracks),
        _ => Vec::new(),
    }
}

impl Core {
    /// Marks a song, an album or an artist for the person.
    pub(crate) fn mark(&mut self, what: What, id: &str, mark: Mark) {
        let what = match what {
            What::Song => Markable::Song,
            What::Album => Markable::Album,
            What::Artist => Markable::Artist,
        };
        let mark = match mark {
            Mark::Rated(stars) => Mark::Rated(stars.min(MAX_STARS)),
            heart => heart,
        };
        let Some(library) = self.library() else {
            self.pending.push(Update::Trouble(super::NO_PLAYER.into()));
            return;
        };
        self.marks.set(library, what, id, mark);
    }

    /// Asks the server once for the song the queue is at: its heart and stars may have
    /// changed since the queue was filled, also from another program.
    pub(super) fn refresh_playing(&mut self) {
        let queue = &self.queue;
        let at = queue.playing();
        let entry = queue.entries().iter().find(|entry| Some(entry.key) == at);
        let id = entry.map(|entry| entry.song.id.clone());
        if id == self.refreshed {
            return;
        }
        self.refreshed = id.clone();
        let (Some(id), Some(library)) = (id, self.library()) else {
            return;
        };

        let (asked, check) = (self.book.stamp(), self.checks);
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            // No answer, no news: the next song asks again.
            if let Ok(song) = library.song(&id) {
                let _ = results.send(Arrived::Playing(check, asked, Box::new(song)));
            }
        });
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests;
