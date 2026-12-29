//! The job that picks the next song and plans how it follows, off the player's thread.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;
use klang_navidrome::Song;

use crate::chooser::{Chooser, Context};
use crate::core::Input;
use crate::library::Library;
use crate::mixer::{Made, Mixer, Transition, album_goes_on, listed_on};
use crate::pool::Pool;

/// Finding the next song and its transition, off the player's thread.
pub(super) struct NextJob {
    pub(super) ask: u64,
    /// The queue's next song; without it the chooser picks.
    pub(super) queued: Option<Song>,
    pub(super) library: Library,
    pub(super) mixer: Arc<Mixer>,
    pub(super) chooser: Arc<Mutex<Box<dyn Chooser>>>,
    pub(super) history: Vec<Song>,
    pub(super) current: Option<Song>,
    pub(super) mix: crate::settings::Mix,
    pub(super) facts: Sender<Input>,
    /// The latest ask: an older one does not plan, which may take a minute.
    pub(super) latest: Arc<AtomicU64>,
    /// Where the plan runs, apart from downloads.
    pub(super) plans: Pool,
}

impl NextJob {
    pub(super) fn run(self) {
        let ask = self.ask;
        let Some(song) = self.choose() else {
            let _ = self.facts.send(Input::NothingMore { ask });
            return;
        };
        // The song playing now may still be downloading (it began early): the plan needs its
        // whole file, and two downloads would share the line. Wait for it first; one that
        // broke off or was trimmed is not fetched again here, the plan is left out.
        let current_path = self
            .current
            .as_ref()
            .and_then(|current| self.library.wait_whole(current));
        let path = match self.library.fetch(&song) {
            Ok(path) => path,
            Err(why) => {
                let _ = self.facts.send(Input::PickFailed {
                    ask,
                    song,
                    why: why.to_string(),
                });
                return;
            }
        };

        let current = self.current.as_ref();
        if current.is_some_and(|current| album_goes_on(current, &song)) {
            let _ = self.facts.send(Input::Picked {
                ask,
                song,
                path,
                transition: Transition::Gapless,
                made: Made::Gapless,
            });
            return;
        }

        // Something is queued at once; the plan, which may take a minute, replaces it.
        let fallback = Transition::Crossfade(self.mix.crossfade_s);
        let quick = Made::Crossfade {
            why: "planning".into(),
        };
        let _ = self.facts.send(Input::Picked {
            ask,
            song: song.clone(),
            path: path.clone(),
            transition: fallback,
            made: quick,
        });

        let (Some(current), Some(current_path)) = (self.current, current_path) else {
            return;
        };
        let (mixer, mix, facts, latest) = (self.mixer, self.mix, self.facts, self.latest);
        let library = self.library;
        self.plans.run(move || {
            // Asked anew while it waited: the plan would be for a song that no longer follows.
            if latest.load(Ordering::Acquire) != ask {
                return;
            }
            // Asks the server, which may take long: only now that something is queued.
            let listed = |id: &str| library.album(id).ok().map(|(_, songs)| songs);
            let (transition, made) = match listed_on(&current, &song, listed) {
                true => {
                    // Before the pick: the song is leveled as it is placed.
                    let _ = facts.send(pair(&current, &song));
                    (Transition::Gapless, Made::Gapless)
                }
                false => mixer.transition((&current, &current_path), (&song, &path), &mix),
            };
            let _ = facts.send(Input::Picked {
                ask,
                song,
                path,
                transition,
                made,
            });
        });
    }

    fn choose(&self) -> Option<Song> {
        if let Some(song) = &self.queued {
            return Some(song.clone());
        }
        let mut chooser = self.chooser.lock().ok()?;
        let current = self.current.as_ref();
        let context = Context {
            library: &self.library,
            current,
            history: &self.history,
        };
        chooser.next(&context)
    }
}

/// The album's list put `then` after `first`.
fn pair(first: &Song, then: &Song) -> Input {
    Input::AlbumPair {
        first: first.id.clone(),
        then: then.id.clone(),
    }
}
