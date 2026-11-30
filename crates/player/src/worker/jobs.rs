//! The player's background work: what jobs report back, and the job that picks the next
//! song and plans how it follows, off the player's thread.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;
use klang_engine::Transition;
use klang_navidrome::Song;

use crate::Start;
use crate::chooser::{Chooser, Context};
use crate::library::Library;
use crate::mixer::{Made, Mixer};

/// What background jobs report.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
pub(super) enum Job {
    /// A song to play now is local.
    Fetched {
        generation: u64,
        song: Song,
        path: PathBuf,
        how: Start,
    },
    /// A song whose file would not play is local again.
    Refetched {
        song: Song,
        path: PathBuf,
    },
    /// A song for the voices is local.
    Local {
        song: Song,
        path: PathBuf,
    },
    /// The next song and how it follows; sent once quickly, again with a better plan.
    Next {
        generation: u64,
        song: Song,
        path: PathBuf,
        transition: Transition,
        made: Made,
    },
    /// The chooser has nothing more.
    Nothing {
        generation: u64,
    },
    Failed {
        song: Song,
        why: String,
    },
}

/// Finding the next song and its transition, off the player's thread.
pub(super) struct NextJob {
    pub(super) generation: u64,
    pub(super) library: Library,
    pub(super) mixer: Arc<Mixer>,
    pub(super) chooser: Arc<Mutex<Box<dyn Chooser>>>,
    pub(super) history: Vec<Song>,
    pub(super) current: Option<(Song, PathBuf)>,
    pub(super) mix: crate::settings::Mix,
    pub(super) jobs: Sender<Job>,
}

impl NextJob {
    pub(super) fn run(self) {
        let generation = self.generation;
        let Some(song) = self.choose() else {
            let _ = self.jobs.send(Job::Nothing { generation });
            return;
        };
        let path = match self.library.fetch(&song) {
            Ok(path) => path,
            Err(why) => {
                let _ = self.jobs.send(Job::Failed {
                    song,
                    why: why.to_string(),
                });
                return;
            }
        };

        // Something is queued at once; the plan, which may take a minute, replaces it.
        let fallback = Transition::Crossfade(self.mix.crossfade_s);
        let quick = Made::Crossfade {
            why: "planning".into(),
        };
        let _ = self.jobs.send(Job::Next {
            generation,
            song: song.clone(),
            path: path.clone(),
            transition: fallback,
            made: quick,
        });

        let Some((current, current_path)) = self.current.as_ref() else {
            return;
        };
        let (transition, made) =
            self.mixer
                .transition((current, current_path), (&song, &path), &self.mix);
        let _ = self.jobs.send(Job::Next {
            generation,
            song,
            path,
            transition,
            made,
        });
    }

    fn choose(&self) -> Option<Song> {
        let mut chooser = self.chooser.lock().ok()?;
        let current = self.current.as_ref().map(|(song, _)| song);
        let context = Context {
            library: &self.library,
            current,
            history: &self.history,
        };
        chooser.next(&context)
    }
}
