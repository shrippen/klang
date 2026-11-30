//! What comes next. This is where the modes differ: a list, a radio, a path, the weather,
//! the clock. A mode hands the player a chooser; the player asks it whenever a song starts.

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
    pub fn played(&self, id: &str) -> bool {
        self.history.iter().any(|song| song.id == id)
            || self.current.is_some_and(|song| song.id == id)
    }
}

pub trait Chooser: Send {
    /// The song after the current one; none ends playback after it. May block (network).
    fn next(&mut self, context: &Context) -> Option<Song>;
}

/// Plays a fixed list, then stops, or hands over to `then` (music that never ends).
pub struct List {
    songs: std::collections::VecDeque<Song>,
    then: Option<Box<dyn Chooser>>,
}

impl List {
    pub fn new(songs: Vec<Song>) -> List {
        List {
            songs: songs.into(),
            then: None,
        }
    }

    /// After the last song, `next` chooses.
    pub fn then(mut self, next: Box<dyn Chooser>) -> List {
        self.then = Some(next);
        self
    }
}

impl Chooser for List {
    fn next(&mut self, context: &Context) -> Option<Song> {
        if let Some(song) = self.songs.pop_front() {
            return Some(song);
        }
        self.then.as_mut()?.next(context)
    }
}

/// Songs that sound like the current one, none twice.
pub struct Radio;

/// Neighbours asked for: enough that a long session still finds unplayed ones.
const RADIO_POOL: usize = 40;

impl Chooser for Radio {
    fn next(&mut self, context: &Context) -> Option<Song> {
        let current = context.current?;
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
            let from = context.current?;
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
    fn a_list_hands_over_when_it_ends() {
        let dir = std::env::temp_dir().join(format!("klang-list-{}", std::process::id()));
        let library = Library::demo(std::path::Path::new(WORLD), &dir).unwrap();
        let songs = library.random(2).unwrap();
        let context = Context {
            library: &library,
            current: None,
            history: &[],
        };

        let mut list = List::new(vec![songs[0].clone()]).then(Box::new(Shuffle));
        assert_eq!(list.next(&context).map(|s| s.id), Some(songs[0].id.clone()));
        assert!(list.next(&context).is_some(), "the list ended in silence");

        let current = songs[0].clone();
        let playing = Context {
            library: &library,
            current: Some(&current),
            history: &[],
        };
        let mut radio = List::new(Vec::new()).then(Box::new(Radio));
        assert!(
            radio.next(&playing).is_some(),
            "radio after the list found nothing"
        );

        let mut alone = List::new(vec![songs[1].clone()]);
        alone.next(&context);
        assert!(alone.next(&context).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
