//! The job that analyses the bars for a skip on the beat, off the player's thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crossbeam_channel::Sender;

use crate::core::{Found, Input, Wanted};
use crate::library::Library;
use crate::mixer::Mixer;
use crate::pool::Pool;

pub(super) struct BarsJob {
    pub(super) library: Library,
    pub(super) mixer: Arc<Mixer>,
    pub(super) facts: Sender<Input>,
    /// Counts the grids asked for: a song left meanwhile is not analysed.
    pub(super) latest: Arc<AtomicU64>,
}

impl BarsJob {
    pub(super) fn queue(self, pool: &Pool, wanted: Wanted) {
        let turn = match wanted {
            Wanted::Grid(_) => self.latest.fetch_add(1, Ordering::AcqRel) + 1,
            Wanted::Head(..) => 0,
        };
        pool.run(move || self.run(wanted, turn));
    }

    fn run(self, wanted: Wanted, turn: u64) {
        let found = match wanted {
            Wanted::Grid(song) => {
                if self.latest.load(Ordering::Acquire) != turn {
                    return;
                }
                // The song playing may still be downloading: its own download is waited
                // for, none is begun here.
                let grid = self.library.wait_whole(&song).and_then(|_| {
                    let grid = self.library.grid(&song);
                    grid.inspect_err(|why| log::warn!("bars of {}: {why}", song.title))
                        .ok()?
                });
                Found::Grid(song.id, grid)
            }
            Wanted::Head(song, path) => {
                let head = self.mixer.head(&song, &path);
                Found::Head(song.id, head)
            }
        };
        let _ = self.facts.send(Input::Beats(found));
    }
}
