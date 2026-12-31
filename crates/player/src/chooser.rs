//! What comes after the queue: a radio, a path, anything, nothing. A mode hands the player a
//! chooser; the player asks it whenever a song starts and the queue holds no other.

use std::time::{SystemTime, UNIX_EPOCH};

use klang_navidrome::Song;

use crate::date::today;
use crate::library::Library;
use crate::station::Station;

/// What a chooser knows when it is asked.
pub struct Context<'a> {
    pub library: &'a Library,
    pub current: Option<&'a Song>,
    /// Songs played this session, oldest first.
    pub history: &'a [Song],
}

impl Context<'_> {
    /// The song to go by: the current one, or the last one if it has ended already.
    pub fn last(&self) -> Option<&Song> {
        self.current.or(self.history.last())
    }

    pub fn played(&self, id: &str) -> bool {
        self.history.iter().any(|song| song.id == id)
            || self.current.is_some_and(|song| song.id == id)
    }
}

pub trait Chooser: Send {
    /// The song after the current one; none ends playback after it. May block (network).
    fn next(&mut self, context: &Context) -> Option<Song>;

    /// The station it plays, if it is one.
    fn station(&self) -> Option<Station> {
        None
    }

    /// A radio or a station the person put on, which goes on without end: the history
    /// tells its songs apart from what the person chose.
    fn radio(&self) -> bool {
        false
    }
}

/// Nothing: the music ends with the queue.
pub struct Silence;

impl Chooser for Silence {
    fn next(&mut self, _context: &Context) -> Option<Song> {
        None
    }
}

/// Songs that sound like the current one, none twice.
pub struct Radio;

/// Neighbours asked for: enough that a long session still finds unplayed ones.
const RADIO_POOL: usize = 40;

impl Chooser for Radio {
    fn next(&mut self, context: &Context) -> Option<Song> {
        let current = context.last()?;
        let near = match context.library.similar(&current.id, RADIO_POOL) {
            Ok(near) => near,
            Err(why) => {
                log::warn!("radio: {why}");
                return context.library.random(1).ok()?.pop();
            }
        };
        near.iter()
            .filter(|neighbour| !context.played(&neighbour.id))
            .find_map(|neighbour| context.library.song(&neighbour.id).ok())
    }
}

/// Songs near a set of seeds, so a radio from an album or an artist stays with it.
pub struct Seeded {
    seeds: Vec<String>,
    /// The seed asked next.
    turn: usize,
}

impl Seeded {
    pub fn new(seeds: Vec<String>) -> Seeded {
        Seeded { seeds, turn: 0 }
    }
}

impl Chooser for Seeded {
    fn radio(&self) -> bool {
        true
    }

    /// Each seed in turn gives its nearest song not played; one with none gives way to the next.
    fn next(&mut self, context: &Context) -> Option<Song> {
        for step in 0..self.seeds.len() {
            let at = (self.turn + step) % self.seeds.len();
            let near = match context.library.similar(&self.seeds[at], RADIO_POOL) {
                Ok(near) => near,
                Err(why) => {
                    log::warn!("seeded radio: {why}");
                    return context.library.random(1).ok()?.pop();
                }
            };
            let found = near
                .iter()
                .filter(|neighbour| !context.played(&neighbour.id))
                .find_map(|neighbour| context.library.song(&neighbour.id).ok());
            if found.is_some() {
                self.turn = at + 1;
                return found;
            }
        }
        context.library.random(1).ok()?.pop()
    }
}

/// From the current song toward a goal in a few steps, then stops on it.
pub struct Path {
    goal: String,
    steps: usize,
    route: Option<std::collections::VecDeque<Song>>,
}

impl Path {
    pub fn new(goal: &Song, steps: usize) -> Path {
        Path {
            goal: goal.id.clone(),
            steps,
            route: None,
        }
    }
}

impl Chooser for Path {
    fn next(&mut self, context: &Context) -> Option<Song> {
        if self.route.is_none() {
            let from = context.last()?;
            let found = context.library.path(&from.id, &self.goal, self.steps);
            let route = route(found, || context.library.song(&self.goal).ok());
            self.route = Some(route.into());
        }
        self.route.as_mut()?.pop_front()
    }
}

/// What `Path` plays: the way found; straight to the goal if there is none; nothing if
/// it could not be asked for.
fn route<E>(found: Result<Vec<Song>, E>, goal: impl FnOnce() -> Option<Song>) -> Vec<Song> {
    match found {
        Ok(way) if way.is_empty() => goal().into_iter().collect(),
        other => other.unwrap_or_default(),
    }
}

/// Anything from the library.
pub struct Shuffle;

impl Chooser for Shuffle {
    fn next(&mut self, context: &Context) -> Option<Song> {
        context.library.random(1).ok()?.pop()
    }
}

/// The most of the last played songs a station leaves out.
const RECENT_MOST: usize = 100;

/// Songs of a station, drawn at random.
pub struct Tuned {
    station: Station,
    pool: Vec<Song>,
    /// Drawn since the pool was loaded.
    given: usize,
}

impl Tuned {
    pub fn new(station: Station, pool: Vec<Song>) -> Tuned {
        Tuned {
            station,
            pool,
            given: 0,
        }
    }
}

impl Tuned {
    /// The next song: none of the last played, half the pool at most `RECENT_MOST`.
    fn draw(&mut self, recent: &[&str], last_artist: Option<&str>) -> Option<Song> {
        let reach = recent_reach(self.pool.len());
        let recent = &recent[recent.len().saturating_sub(reach)..];
        let at = pick(&self.pool, recent, last_artist, roll())?;
        self.given += 1;
        Some(self.pool[at].clone())
    }

    /// The first song of a station just tuned to: not the one playing now.
    pub(crate) fn first(&mut self, now: Option<&Song>) -> Option<Song> {
        let recent: Vec<&str> = now.map(|song| song.id.as_str()).into_iter().collect();
        self.draw(&recent, now.map(|song| song.artist.as_str()))
    }

    /// A pool that is through is loaded anew; one that does not load stays.
    fn reload(&mut self, library: &Library) {
        match library.station_pool(self.station, today()) {
            Ok(pool) if !pool.is_empty() => self.pool = pool,
            Ok(_) => {}
            Err(why) => log::warn!("station {}: {why}", self.station.id()),
        }
        self.given = 0;
    }
}

impl Chooser for Tuned {
    fn radio(&self) -> bool {
        true
    }

    fn next(&mut self, context: &Context) -> Option<Song> {
        if self.given >= self.pool.len() {
            self.reload(context.library);
        }
        let played = context.history.iter().chain(context.current);
        let recent: Vec<&str> = played.map(|song| song.id.as_str()).collect();
        self.draw(&recent, context.last().map(|song| song.artist.as_str()))
    }

    fn station(&self) -> Option<Station> {
        Some(self.station)
    }
}

/// The place in `pool` of the song to play: none of `recent`, not by `last_artist` where
/// there is another one; `draw` chooses among the rest.
fn pick(pool: &[Song], recent: &[&str], last_artist: Option<&str>, draw: u64) -> Option<usize> {
    let mut left: Vec<usize> = (0..pool.len())
        .filter(|at| !recent.contains(&pool[*at].id.as_str()))
        .collect();
    if left.is_empty() {
        left = (0..pool.len()).collect();
    }
    let others: Vec<usize> = left
        .iter()
        .copied()
        .filter(|at| Some(pool[*at].artist.as_str()) != last_artist)
        .collect();
    let among = if others.is_empty() { left } else { others };

    let at = draw.checked_rem(among.len() as u64)?;
    Some(among[at as usize])
}

/// How many of the last played songs a pool of `pool` leaves out.
fn recent_reach(pool: usize) -> usize {
    (pool / 2).min(RECENT_MOST)
}

/// A number from the clock, mixed (splitmix64).
fn roll() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut z = now.map_or(0, |since| since.as_nanos() as u64);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod pick_tests {
    use super::*;

    fn pool(artists: &[(&str, &str)]) -> Vec<Song> {
        artists
            .iter()
            .map(|(id, artist)| Song {
                id: id.to_string(),
                artist: artist.to_string(),
                ..Song::default()
            })
            .collect()
    }

    fn drawn(pool: &[Song], recent: &[&str], last: Option<&str>) -> Vec<&'static str> {
        let mut ids: Vec<&str> = (0..100)
            .filter_map(|draw| pick(pool, recent, last, draw))
            .map(|at| match pool[at].id.as_str() {
                "a" => "a",
                "b" => "b",
                "c" => "c",
                other => panic!("{other}"),
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    #[test]
    fn nothing_recent_is_drawn() {
        let pool = pool(&[("a", "x"), ("b", "y"), ("c", "z")]);
        assert_eq!(drawn(&pool, &["a"], None), ["b", "c"]);
    }

    #[test]
    fn the_last_artist_waits_where_another_is_there() {
        let songs = pool(&[("a", "x"), ("b", "x"), ("c", "y")]);
        assert_eq!(drawn(&songs, &[], Some("x")), ["c"]);
        let only = pool(&[("a", "x"), ("b", "x")]);
        assert_eq!(drawn(&only, &[], Some("x")), ["a", "b"]);
    }

    /// A pool that was all heard lately still gives a song.
    #[test]
    fn with_only_recent_songs_one_of_them_comes() {
        let songs = pool(&[("a", "x"), ("b", "y")]);
        assert_eq!(drawn(&songs, &["a", "b"], None), ["a", "b"]);
        assert_eq!(pick(&[], &[], None, 3), None);
    }

    /// Half the pool, at most 100: a pool of 10 never repeats within the last 5.
    #[test]
    fn recent_reaches_half_the_pool() {
        assert_eq!(recent_reach(10), 5);
        assert_eq!(recent_reach(1000), 100);
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests {
    use super::*;

    const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");

    #[test]
    fn without_a_way_a_path_still_goes_to_its_goal() {
        let goal = Song {
            id: "goal".into(),
            ..Song::default()
        };
        let ids = |found: Result<Vec<Song>, ()>| {
            let route = route(found, || Some(goal.clone()));
            route.into_iter().map(|song| song.id).collect::<Vec<_>>()
        };

        assert_eq!(ids(Ok(Vec::new())), ["goal"]);
        assert!(ids(Err(())).is_empty(), "a server that does not answer");
    }

    #[test]
    fn the_radio_finds_a_song_not_played_yet() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::demo(std::path::Path::new(WORLD), dir.path()).unwrap();
        let current = library.random(1).unwrap().remove(0);
        let mut context = Context {
            library: &library,
            current: Some(&current),
            history: &[],
        };
        let first = Radio.next(&context).expect("the radio found nothing");
        assert_ne!(first.id, current.id);

        let played = [first.clone()];
        context.history = &played;
        let second = Radio.next(&context).expect("the radio found no second");
        assert!(second.id != first.id && second.id != current.id);

        // The song ended before the radio was asked: it goes by the last one.
        let played = [current.clone()];
        context.current = None;
        context.history = &played;
        let after = Radio.next(&context).expect("nothing after the end");
        assert_ne!(after.id, current.id);
    }

    #[test]
    fn a_seeded_radio_turns_through_its_seeds() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::demo(std::path::Path::new(WORLD), dir.path()).unwrap();
        let seeds = library.random(2).unwrap();
        let ids: Vec<String> = seeds.iter().map(|seed| seed.id.clone()).collect();
        let mut chooser = Seeded::new(ids.clone());
        let mut history: Vec<Song> = Vec::new();
        let near = |id: &str| -> Vec<String> {
            let near = library.similar(id, RADIO_POOL).unwrap();
            near.into_iter().map(|n| n.id).collect()
        };
        let (first_near, second_near) = (near(&ids[0]), near(&ids[1]));

        for turn in 0..2 {
            let context = Context {
                library: &library,
                current: None,
                history: &history,
            };
            let song = chooser.next(&context).expect("the radio found nothing");
            let wanted = if turn == 0 { &first_near } else { &second_near };
            assert!(
                wanted.contains(&song.id),
                "turn {turn}: {} is no neighbour",
                song.id
            );
            assert!(!history.iter().any(|played| played.id == song.id));
            history.push(song);
        }
    }

    #[test]
    fn a_seeded_radio_without_seeds_plays_anything() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::demo(std::path::Path::new(WORLD), dir.path()).unwrap();
        let context = Context {
            library: &library,
            current: None,
            history: &[],
        };
        let song = Seeded::new(Vec::new()).next(&context);
        assert!(song.is_some());
    }

    /// Tuned to a station: its songs only, none again within half the pool, also when the
    /// pool is through and loaded anew.
    #[test]
    fn a_station_does_not_repeat_soon() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::demo(std::path::Path::new(WORLD), dir.path()).unwrap();
        let station = Station::Decade(1980);
        let pool = library.station_pool(station, today()).unwrap();
        let reach = recent_reach(pool.len());
        let mut chooser = Tuned::new(station, pool.clone());
        let mut history: Vec<Song> = Vec::new();

        for _ in 0..pool.len() * 3 {
            let context = Context {
                library: &library,
                current: None,
                history: &history,
            };
            let song = chooser.next(&context).expect("the station ran dry");
            assert!(pool.iter().any(|one| one.id == song.id));
            let recent = &history[history.len().saturating_sub(reach)..];
            assert!(recent.iter().all(|one| one.id != song.id), "{}", song.id);
            history.push(song);
        }
        assert_eq!(chooser.station(), Some(station));
    }
}
