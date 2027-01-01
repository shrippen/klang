//! The job that analyses the bars for a skip on the beat, off the player's thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crossbeam_channel::Sender;

use super::Runner;
use crate::core::{Found, Input, Wanted};
use crate::library::Library;
use crate::mixer::Mixer;
use crate::pool::Pool;

impl Runner {
    /// A wish that goes to the core as it is; a skip onto the beat counts from where the
    /// song is now.
    pub(super) fn wish(&mut self, input: Input) {
        if matches!(input, Input::Skip) {
            let engine = self.parts.engine.status();
            self.heard_at(&engine);
        }
        self.step(input);
    }

    /// The bars a skip on the beat needs.
    pub(super) fn analyse(&self, wanted: Wanted) {
        let job = BarsJob {
            library: self.parts.library.clone(),
            mixer: self.mixer.clone(),
            facts: self.facts.0.clone(),
            latest: self.latest_grid.clone(),
        };
        job.queue(&self.bars, wanted);
    }
}

struct BarsJob {
    library: Library,
    mixer: Arc<Mixer>,
    facts: Sender<Input>,
    /// Counts the grids asked for: a song left meanwhile is not analysed.
    latest: Arc<AtomicU64>,
}

impl BarsJob {
    fn queue(self, pool: &Pool, wanted: Wanted) {
        let turn = match wanted {
            Wanted::Grid(_) => self.latest.fetch_add(1, Ordering::AcqRel) + 1,
            Wanted::Head(..) => 0,
        };
        pool.run(move || self.run(wanted, turn));
    }

    fn run(self, wanted: Wanted, turn: u64) {
        let found = match wanted {
            Wanted::Grid(song) => {
                let asked = || self.latest.load(Ordering::Acquire) == turn;
                // The song playing may still be downloading: its own download is waited
                // for, none is begun here.
                let wait = || self.library.wait_whole(&song);
                let analyse = || {
                    let grid = self.library.grid(&song);
                    grid.inspect_err(|why| log::warn!("bars of {}: {why}", song.title))
                        .ok()?
                };
                let Some(grid) = waited(asked, wait, analyse) else {
                    return;
                };
                match grid.is_none().then(|| self.library.pulse(&song)).flatten() {
                    Some(pulse) => Found::Pulse(song.id, pulse),
                    None => Found::Grid(song.id, grid),
                }
            }
            Wanted::Head(song, path) => {
                let head = self.mixer.head(&song, &path);
                Found::Head(song.id, head)
            }
        };
        let _ = self.facts.send(Input::Beats(found));
    }
}

/// What `analyse` finds once `wait` has the file; `None` for a song not asked for any more.
fn waited<F, G>(
    asked: impl Fn() -> bool,
    wait: impl FnOnce() -> Option<F>,
    analyse: impl FnOnce() -> Option<G>,
) -> Option<Option<G>> {
    if !asked() {
        return None;
    }
    let file = wait();
    // Left while its download was waited for: the song asked for now goes first.
    if !asked() {
        return None;
    }
    Some(file.and_then(|_| analyse()))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A song left while its download was waited for is not analysed.
    #[test]
    fn a_song_left_during_the_download_is_not_analysed() {
        let asked = Cell::new(true);
        let wait = || {
            asked.set(false);
            Some(())
        };

        let found = waited(
            || asked.get(),
            wait,
            || -> Option<()> { panic!("analysed") },
        );

        assert_eq!(found, None);
    }
}
