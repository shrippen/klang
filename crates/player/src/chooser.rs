//! What comes after the queue: a radio, a path, anything, nothing. A mode hands the player a
//! chooser; the player asks it whenever a song starts and the queue holds no other.

use klang_navidrome::Song;

use crate::library::Library;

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
            let route = context
                .library
                .path(&from.id, &self.goal, self.steps)
                .unwrap_or_default();
            self.route = Some(route.into());
        }
        self.route.as_mut()?.pop_front()
    }
}

/// Anything from the library.
pub struct Shuffle;

impl Chooser for Shuffle {
    fn next(&mut self, context: &Context) -> Option<Song> {
        context.library.random(1).ok()?.pop()
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests {
    use super::*;

    const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");

    #[test]
    fn the_radio_finds_a_song_not_played_yet() {
        let dir = std::env::temp_dir().join(format!("klang-radio-{}", std::process::id()));
        let library = Library::demo(std::path::Path::new(WORLD), &dir).unwrap();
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
        let _ = std::fs::remove_dir_all(dir);
        assert_ne!(after.id, current.id);
    }

    #[test]
    fn a_seeded_radio_turns_through_its_seeds() {
        let dir = std::env::temp_dir().join(format!("klang-seeded-{}", std::process::id()));
        let library = Library::demo(std::path::Path::new(WORLD), &dir).unwrap();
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
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_seeded_radio_without_seeds_plays_anything() {
        let dir = std::env::temp_dir().join(format!("klang-seedless-{}", std::process::id()));
        let library = Library::demo(std::path::Path::new(WORLD), &dir).unwrap();
        let context = Context {
            library: &library,
            current: None,
            history: &[],
        };
        let song = Seeded::new(Vec::new()).next(&context);
        let _ = std::fs::remove_dir_all(dir);
        assert!(song.is_some());
    }
}
