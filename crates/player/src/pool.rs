//! A fixed number of threads for the player's background work (downloads, the chooser,
//! transition plans, scrobbles): many jobs queue, never many threads.

use crossbeam_channel::Sender;

/// Threads at most; a download waits while all are busy.
const THREADS: usize = 4;

type Work = Box<dyn FnOnce() + Send>;

pub(crate) struct Pool {
    work: Sender<Work>,
}

impl Pool {
    pub(crate) fn new() -> Pool {
        let (work, queue) = crossbeam_channel::unbounded::<Work>();
        for index in 0..THREADS {
            let queue = queue.clone();
            std::thread::Builder::new()
                .name(format!("klang-job-{index}"))
                .spawn(move || {
                    // Ends when the pool is dropped and the queue is empty.
                    for job in queue {
                        job();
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
