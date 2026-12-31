//! A fixed number of threads for the player's background work: many jobs queue, never
//! many threads. Two lanes, so a transition plan, which may take a minute, never holds
//! up a download.

use std::panic::{AssertUnwindSafe, catch_unwind};

use crossbeam_channel::Sender;

/// What a pool's threads do.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Lane {
    /// Downloads, the chooser, scrobbles: quick, and someone waits for them.
    Downloads,
    /// Transition plans: slow, and a late one only means a plainer mix.
    Plans,
    /// The DJ's questions: nobody waits for them.
    Guests,
    /// The bars for skips on the beat: nobody waits for them either.
    Bars,
}

impl Lane {
    /// Threads at most; work waits while all are busy.
    pub(crate) fn threads(self) -> usize {
        match self {
            Lane::Downloads => 4,
            Lane::Plans => 2,
            Lane::Guests | Lane::Bars => 1,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Lane::Downloads => "klang-job",
            Lane::Plans => "klang-plan",
            Lane::Guests => "klang-dj",
            Lane::Bars => "klang-bars",
        }
    }
}

type Work = Box<dyn FnOnce() + Send>;

#[derive(Clone)]
pub(crate) struct Pool {
    work: Sender<Work>,
}

impl Pool {
    pub(crate) fn new(lane: Lane) -> Pool {
        let (work, queue) = crossbeam_channel::unbounded::<Work>();
        for index in 0..lane.threads() {
            let queue = queue.clone();
            std::thread::Builder::new()
                .name(format!("{}-{index}", lane.name()))
                .spawn(move || {
                    // Ends when the pool is dropped and the queue is empty.
                    for job in queue {
                        // One that panics (the hook has said so) takes only itself along: a
                        // lane that lost its threads would load no song any more.
                        let _ = catch_unwind(AssertUnwindSafe(job));
                    }
                })
                .expect("a job thread starts");
        }
        Pool { work }
    }

    pub(crate) fn run(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.work.send(Box::new(job));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// How long a quick job may take to start.
    const PROMPT: Duration = Duration::from_secs(1);

    #[test]
    fn a_download_does_not_wait_behind_long_plans() {
        let downloads = Pool::new(Lane::Downloads);
        let plans = Pool::new(Lane::Plans);

        // Every planning thread busy, more plans waiting.
        let (release, hold) = crossbeam_channel::unbounded::<()>();
        for _ in 0..Lane::Plans.threads() + 2 {
            let hold = hold.clone();
            plans.run(move || {
                let _ = hold.recv();
            });
        }

        let (done, finished) = crossbeam_channel::bounded(1);
        downloads.run(move || {
            let _ = done.send(());
        });
        let prompt = finished.recv_timeout(PROMPT).is_ok();
        drop(release);
        assert!(prompt, "the download waited behind plans");
    }

    #[test]
    fn a_job_that_panics_costs_no_thread() {
        let downloads = Pool::new(Lane::Downloads);
        for _ in 0..Lane::Downloads.threads() {
            downloads.run(|| panic!("a job's own fault"));
        }

        let (done, finished) = crossbeam_channel::bounded(1);
        downloads.run(move || {
            let _ = done.send(());
        });

        assert!(finished.recv_timeout(PROMPT).is_ok(), "no thread is left");
    }
}
