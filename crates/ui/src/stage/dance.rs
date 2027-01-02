//! Which preset Milkdrop shows, when it changes and whether its picture moves. Knows no card
//! and no Qt: what the leading item is told comes in, what to load goes out.
//!
//! ```text
//!  Told ──► Dance (Shelf, Picker, Turn) ──► load this preset
//!             └ playing ──pause──► settling (0.8 s) ──► still: nothing loads, nothing moves
//! ```
//!
//! Opened paused it loads one preset and settles. Told to follow another window's preset it
//! chooses nothing itself, unless that preset is not in the folder or does not load.
//!
//! A preset that stays black for `DARK_AFTER` seconds of music is dropped like a broken one,
//! unless it is held or was chosen by hand.
//!
//! When the picture rests is said in `Dance::keep_pace`, nowhere else.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use klang_milkdrop::{Hold, Light, Motion, Picker, Shelf, State, Turn};
use serde_json::Value;

/// Seconds a paused picture takes to come to rest.
const SETTLE: f64 = 0.8;
/// Paused, after so many presets that did not load no other is tried.
const GIVE_UP: u32 = 8;
/// The most a late frame moves on.
const LONGEST: f64 = 0.1;
/// Seconds of music a preset may stay black.
const DARK_AFTER: f64 = 3.0;
/// Seconds a preset has run before a station's new title changes it: titles can come
/// quickly after one another.
const TITLE_APART: f64 = 10.0;
/// Root mean square of the samples below which the music is too quiet to say anything about
/// a preset: -40 dB of full scale.
const QUIET: f64 = 328.0;

/// What an item was told.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Told {
    /// Of the presets; "" none.
    pub(super) folder: String,
    /// Grows when presets arrive: the same folder may hold others then.
    pub(super) stocked: i32,
    /// The id of the song heard; "" none.
    pub(super) song: String,
    /// What the station on names as running; "" nothing.
    pub(super) title: String,
    /// `KlangApp.grid`, the bars of a song.
    pub(super) grid: String,
    /// A JSON list of preset fingerprints (`Preset::fingerprint`).
    pub(super) favorites: String,
    /// The preset another window chose; "": this one chooses.
    pub(super) follow: String,
    /// Seconds into the song.
    pub(super) position: f64,
    /// Of the song heard, 0..1; None where unknown.
    pub(super) energy: Option<f32>,
    pub(super) live: bool,
    pub(super) held: bool,
    pub(super) damped: bool,
    pub(super) only_favorites: bool,
    /// Another item of its window chooses: this one only shows the picture.
    pub(super) mute: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Command {
    Next,
    Previous,
}

/// As `MilkdropItem.status` in QML; `milkdrop_item.h` has the same numbers.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Status {
    #[default]
    Scanning = 0,
    /// The folder is none.
    NoFolder = 1,
    /// The folder has no presets.
    Empty = 2,
    Loading = 3,
    Shown = 4,
    /// No preset loads.
    Failed = 5,
    /// Paused before anything was looked for.
    Resting = 6,
}

#[derive(Default)]
struct Bars {
    song: String,
    /// Seconds into the song where bars begin.
    at: Vec<f64>,
    /// Indices into `at` that are no bar start to go by.
    unsure: Vec<usize>,
}

impl Bars {
    /// The window has one grid, loaded for other songs too: what is held of `song`, the
    /// one heard, is not given up for another's.
    fn take(&mut self, grid: &str, song: &str) {
        let read = Bars::read(grid);
        if read.song == song || self.song != song {
            *self = read;
        }
    }

    fn read(grid: &str) -> Bars {
        let value: Value = serde_json::from_str(grid).unwrap_or_default();
        let at = value["bars"].as_array();
        Bars {
            song: value["id"].as_str().unwrap_or_default().to_owned(),
            at: at.map_or_else(Vec::new, |all| {
                all.iter().filter_map(Value::as_f64).collect()
            }),
            unsure: value["unsure"].as_array().map_or_else(Vec::new, |all| {
                let all = all.iter().filter_map(Value::as_u64);
                all.map(|at| at as usize).collect()
            }),
        }
    }
}

pub(super) struct Dance {
    told: Told,
    bars: Bars,
    shelf: Option<Shelf>,
    motion: Vec<Motion>,
    /// Where the favorites are on the shelf.
    kept: Vec<usize>,
    scan: Option<JoinHandle<Shelf>>,
    seed: u64,
    picker: Picker,
    turn: Turn,
    current: Option<usize>,
    /// Wishes not yet fulfilled.
    wishes: Vec<Command>,
    /// Seconds drawn; stands still with the picture.
    time: f64,
    /// A new folder or preset to follow is not shown yet: one, paused or not.
    owed: bool,
    /// The preset last asked for is on its way.
    pending: bool,
    /// Presets that did not load, in a row, while paused.
    failed: u32,
    /// 1 while playing, down to 0 at rest.
    pace: f64,
    /// The last title a station named.
    title: String,
    /// The current preset was chosen at this `time`.
    taken_at: f64,
    /// `told.position` came at this `time`.
    heard_at: f64,
    /// The last look at the picture found it black.
    dark: bool,
    /// Seconds of music it has been.
    dark_for: f64,
    /// The last samples were not too quiet.
    audible: bool,
    /// Somebody chose the current preset: it stays, black or not.
    by_hand: bool,
    /// One preset is being blended into the next.
    blending: bool,
    /// A preset to follow that is not there or did not load: it is not followed.
    gone: String,
}

impl Dance {
    pub(super) fn new(seed: u64) -> Dance {
        Dance {
            told: Told::default(),
            bars: Bars::default(),
            shelf: None,
            motion: Vec::new(),
            kept: Vec::new(),
            scan: None,
            seed,
            picker: Picker::new(seed),
            turn: Turn::new(),
            current: None,
            wishes: Vec::new(),
            time: 0.0,
            owed: false,
            pending: false,
            failed: 0,
            pace: 0.0,
            title: String::new(),
            taken_at: 0.0,
            heard_at: 0.0,
            dark: false,
            dark_for: 0.0,
            audible: false,
            by_hand: false,
            blending: false,
            gone: String::new(),
        }
    }

    pub(super) fn tell(&mut self, told: &Told) {
        if told.folder != self.told.folder || told.stocked != self.told.stocked {
            self.shelf = None;
            self.scan = None;
            self.current = None;
            self.motion.clear();
            self.kept.clear();
            // what was shown and what did not load are numbers on the old shelf
            self.picker = Picker::new(self.seed);
            self.owed = true;
            self.pending = false;
            self.failed = 0;
            self.dark = false;
            self.gone.clear();
        }
        if told.follow != self.told.follow && !told.follow.is_empty() {
            self.owed = true;
            self.failed = 0;
        }
        if told.song != self.told.song {
            self.turn.song_changed();
        }
        // the same title again, after a new connection, is no new one
        if !told.title.is_empty() && told.title != self.title {
            self.title.clone_from(&told.title);
            if self.time - self.taken_at >= TITLE_APART {
                self.turn.song_changed();
            }
        }
        if told.grid != self.told.grid || told.song != self.told.song {
            self.bars.take(&told.grid, &told.song);
        }
        if told.position != self.told.position || told.song != self.told.song {
            self.heard_at = self.time;
        }
        let hold = match told.held {
            true => Hold::Held,
            false => Hold::Free,
        };
        self.turn.set_hold(hold);
        let chosen_anew = told.favorites != self.told.favorites;
        self.told = told.clone();
        if chosen_anew {
            self.find_kept();
        }
    }

    /// Somebody asks, paused or not: the picture runs until the preset is there.
    pub(super) fn wish(&mut self, wish: Command) {
        self.wishes.push(wish);
        self.failed = 0;
        self.pace = 1.0;
    }

    /// What a look at the picture found.
    pub(super) fn saw(&mut self, light: Light) {
        self.dark = light == Light::Dark;
    }

    /// The samples heard now.
    pub(super) fn hear(&mut self, samples: &[i16]) {
        let squares = samples.iter().map(|&s| f64::from(s) * f64::from(s));
        let mean = squares.sum::<f64>() / samples.len().max(1) as f64;
        self.audible = mean.sqrt() > QUIET;
    }

    /// Whether the show still blends: a pause lets it finish.
    pub(super) fn set_blending(&mut self, blending: bool) {
        self.blending = blending;
    }

    /// Paused at rest on a black picture: the cover says more.
    pub(super) fn blank(&self) -> bool {
        self.dark && !self.told.live && !self.awake()
    }

    /// The picture moves: it is drawn anew, and presets load.
    pub(super) fn awake(&self) -> bool {
        self.told.live || self.pace > 0.0
    }

    /// Seconds to draw the picture at.
    pub(super) fn time(&self) -> f64 {
        self.time
    }

    pub(super) fn told(&self) -> &Told {
        &self.told
    }

    /// Goes on by `seconds`; `shown` is what the picture says. The preset to load now.
    pub(super) fn step(&mut self, seconds: f64, shown: &State) -> Option<PathBuf> {
        let seconds = seconds.min(LONGEST);
        // counting goes on at rest
        self.stock();
        self.keep_pace(seconds, shown);
        if !self.awake() {
            return None;
        }
        self.time += seconds * self.pace;
        self.shelf.as_ref()?;

        if let State::Failed(path) = shown
            && self.path().is_some_and(|current| current == path)
            && let Some(failed) = self.current.take()
        {
            self.picker.failed(failed);
            // the followed one: another of the folder instead, rather than none
            if self.following() && Path::new(&self.told.follow) == path {
                self.gone.clone_from(&self.told.follow);
            }
            if !self.following() {
                self.failed += 1;
            }
        }
        if let Some(next) = self.instead_of_black(seconds, shown) {
            return self.take(next);
        }
        if self.told.live {
            self.failed = 0;
        } else if self.failed >= GIVE_UP {
            self.owed = false;
            return None;
        }
        let index = self.choose();
        self.owed = false;
        self.take(index?)
    }

    /// `index` is the preset now; what to load for it.
    fn take(&mut self, index: usize) -> Option<PathBuf> {
        self.current = Some(index);
        self.taken_at = self.time;
        self.pending = true;
        // loaded while paused, it gets its time to settle
        self.pace = 1.0;
        self.dark = false;
        self.dark_for = 0.0;
        self.path().map(Path::to_path_buf)
    }

    /// Another preset, once this one was black for too long while the music sounded.
    fn instead_of_black(&mut self, seconds: f64, shown: &State) -> Option<usize> {
        if !self.dark {
            self.dark_for = 0.0;
            return None;
        }
        // silence and quiet passages say nothing
        let heard = self.told.live && self.audible && *shown == State::Shown;
        let theirs = self.told.held || self.by_hand || self.following();
        if !heard || theirs || self.pending {
            return None;
        }
        self.dark_for += seconds;
        if self.dark_for < DARK_AFTER {
            return None;
        }
        self.dark_for = 0.0;
        self.picker.failed(self.current?);
        let next = self.pick()?;
        self.turn.by_hand(self.time);
        Some(next)
    }

    /// When the picture rests: the one place that says so.
    ///
    /// ```text
    ///  playing                                        moves
    ///  paused, the preset asked for is on its way     moves
    ///  paused, a new folder or a wish has no preset   moves, once there are some
    ///  paused while blending                          moves until the blend is done
    ///  else                                           comes to rest within SETTLE
    /// ```
    ///
    /// `shown` alone says nothing: a picture may still be loading what another folder's
    /// shelf asked for, and that never comes.
    fn keep_pace(&mut self, seconds: f64, shown: &State) {
        self.pending &= *shown == State::Loading;
        if self.shelf.is_some() && self.presets() == 0 {
            self.wishes.clear();
        }
        let wanted = self.presets() > 0 && (self.owed || !self.wishes.is_empty());
        if self.told.live || wanted || self.blending {
            self.pace = 1.0;
        } else if !self.pending {
            self.pace = (self.pace - seconds / SETTLE).max(0.0);
        }
    }

    /// The picture is drawn again: it moves, or its folder is still looked through.
    pub(super) fn busy(&self) -> bool {
        self.awake() || self.scanning()
    }

    /// The preset to change to, if one is due.
    fn choose(&mut self) -> Option<usize> {
        if self.following() {
            let shelf = self.shelf.as_ref()?;
            match shelf.find(Path::new(&self.told.follow)) {
                Some(index) => return self.follow(index),
                None => self.gone.clone_from(&self.told.follow),
            }
        }
        if let Some(wish) = (!self.wishes.is_empty()).then(|| self.wishes.remove(0)) {
            self.turn.by_hand(self.time);
            self.by_hand = true;
            return match wish {
                Command::Next => self.pick(),
                // without one before and none shown, any
                Command::Previous => {
                    let before = self.picker.previous();
                    before.or_else(|| self.current.is_none().then(|| self.pick()).flatten())
                }
            };
        }
        // the first one: its half minute begins now
        if self.current.is_none() {
            self.turn.by_hand(self.time);
            self.by_hand = false;
            return self.pick();
        }
        let next_bar = self.next_bar();
        if !self.told.live || !self.turn.poll(self.time, next_bar) {
            return None;
        }
        self.by_hand = false;
        self.pick()
    }

    /// The other window's preset, when it is another one. Kept in the history: alone again,
    /// this one goes on from it.
    fn follow(&mut self, index: usize) -> Option<usize> {
        self.wishes.clear();
        if self.current == Some(index) {
            return None;
        }
        self.picker.chose(index);
        self.turn.by_hand(self.time);
        // the other one says whether to drop it
        self.by_hand = true;
        Some(index)
    }

    /// Another window's preset is the one to show.
    fn following(&self) -> bool {
        !self.told.follow.is_empty() && self.told.follow != self.gone
    }

    /// The preset to follow that cannot be shown; "" none.
    pub(super) fn missing(&self) -> &str {
        match self.following() {
            true => "",
            false if self.told.follow.is_empty() => "",
            false => &self.gone,
        }
    }

    fn pick(&mut self) -> Option<usize> {
        // without a favorite in the folder all of it, and `no_favorite` says so
        let wanted = self.told.only_favorites && !self.kept.is_empty();
        let only = wanted.then_some(self.kept.as_slice());
        self.picker.next(&self.motion, only, self.told.energy)
    }

    /// Looks up the favorites on the shelf, by content.
    fn find_kept(&mut self) {
        let Some(shelf) = &self.shelf else {
            return;
        };
        // As the window reads the list: an entry that is no text is passed over.
        let listed: Vec<serde_json::Value> =
            serde_json::from_str(&self.told.favorites).unwrap_or_default();
        let wanted: HashSet<&str> = listed.iter().filter_map(|kept| kept.as_str()).collect();
        let presets = shelf.presets().iter().enumerate();
        self.kept = presets
            .filter(|(_, preset)| wanted.contains(preset.fingerprint().as_str()))
            .map(|(index, _)| index)
            .collect();
    }

    /// When the next bar begins, on the clock of `time`.
    fn next_bar(&self) -> Option<f64> {
        if self.bars.song != self.told.song || self.told.song.is_empty() {
            return None;
        }
        let position = self.told.position + (self.time - self.heard_at);
        let next = self.bars.at.iter().position(|&bar| bar > position)?;
        // Where the count slipped, no bar is waited for.
        if self.bars.unsure.contains(&next) {
            return None;
        }
        Some(self.time + (self.bars.at[next] - position))
    }

    /// Looks through the folder on a thread of its own, once.
    fn stock(&mut self) {
        if self.shelf.is_some() || self.told.folder.is_empty() {
            return;
        }
        if self.scan.is_none() {
            let folder = PathBuf::from(&self.told.folder);
            let scan = std::thread::Builder::new().name("milkdrop shelf".into());
            self.scan = scan.spawn(move || Shelf::scan(&[folder])).ok();
        }
        let Some(scan) = self.scan.take_if(|scan| scan.is_finished()) else {
            return;
        };
        let shelf = scan.join().unwrap_or_else(|_| Shelf::scan(&[]));
        self.motion = shelf.presets().iter().map(|p| p.motion()).collect();
        self.shelf = Some(shelf);
        self.find_kept();
    }

    /// Whether the folder is still being looked through: ask again.
    pub(super) fn scanning(&self) -> bool {
        self.scan.is_some()
    }

    pub(super) fn status(&self, shown: &State) -> Status {
        let folder = Path::new(&self.told.folder);
        if self.told.folder.is_empty() || !folder.is_dir() {
            return Status::NoFolder;
        }
        let Some(shelf) = &self.shelf else {
            return match self.scan {
                Some(_) => Status::Scanning,
                None => Status::Resting,
            };
        };
        if shelf.presets().is_empty() {
            return Status::Empty;
        }
        match shown {
            State::Shown => Status::Shown,
            State::Failed(_) if self.current.is_none() || self.following() => Status::Failed,
            _ => Status::Loading,
        }
    }

    /// Only favorites are wanted and the folder holds none.
    pub(super) fn no_favorite(&self) -> bool {
        self.told.only_favorites && self.presets() > 0 && self.kept.is_empty()
    }

    /// Of the preset at `path`. The one chosen may still be loading while another shows.
    pub(super) fn fingerprint(&self, path: &Path) -> Option<String> {
        let shelf = self.shelf.as_ref()?;
        // Asked at every picture: the search through all is for the time of loading only.
        let current = self.current.filter(|_| self.path() == Some(path));
        let index = current.or_else(|| shelf.find(path))?;
        Some(shelf.presets().get(index)?.fingerprint())
    }

    /// Presets found; 0 while looking.
    pub(super) fn presets(&self) -> usize {
        self.shelf.as_ref().map_or(0, |s| s.presets().len())
    }

    pub(super) fn cut(&self) -> bool {
        self.shelf.as_ref().is_some_and(Shelf::cut)
    }

    /// Of the preset chosen.
    pub(super) fn path(&self) -> Option<&Path> {
        let shelf = self.shelf.as_ref()?;
        Some(shelf.presets().get(self.current?)?.path())
    }
}

/// `{rate, samples: [l, r, ...]}` as the player reports it.
pub(super) fn heard(samples: &str) -> Option<(u32, Vec<i16>)> {
    let value: Value = serde_json::from_str(samples).ok()?;
    let rate = u32::try_from(value["rate"].as_u64()?).ok()?;
    let all = value["samples"].as_array()?.iter();
    let samples: Vec<i16> = all
        .filter_map(|v| i16::try_from(v.as_i64()?).ok())
        .collect();
    (!samples.is_empty()).then_some((rate, samples))
}

#[cfg(test)]
mod tests;
