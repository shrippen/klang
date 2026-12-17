//! The queue kept over a restart: one YAML file, rewritten whole when the queue changes, the
//! music pauses or the player closes, and now and then for the position.
//!
//! ```yaml
//! at: 1
//! position-s: 63.2
//! songs: [{ id: …, title: …, … }, …]
//! ```

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::core::{Kept, Queue};
use crate::{history, settings};

/// How often the position is written while the music plays: what a crash costs.
const EVERY: Duration = Duration::from_secs(30);

/// Where the app keeps the person's queue: beside the listening log.
pub fn path() -> PathBuf {
    history::path().with_file_name("queue.yaml")
}

pub(crate) struct Keeper {
    file: PathBuf,
    /// The queue last written, to tell a new one by its address.
    queue: Arc<Queue>,
    last: Instant,
}

impl Keeper {
    /// The queue of the last run, if one can be read, and who writes it from now on.
    pub(crate) fn open(file: PathBuf, queue: Arc<Queue>) -> (Option<Kept>, Keeper) {
        let kept = std::fs::read_to_string(&file).ok().and_then(|text| {
            serde_norway::from_str(&text)
                .map_err(|why| log::warn!("queue {} not readable: {why}", file.display()))
                .ok()
        });
        let keeper = Keeper {
            file,
            queue,
            last: Instant::now(),
        };
        (kept, keeper)
    }

    /// Whether it is time to write: another queue, or the position is old.
    pub(crate) fn due(&self, queue: &Arc<Queue>) -> bool {
        !Arc::ptr_eq(&self.queue, queue) || self.last.elapsed() >= EVERY
    }

    /// A queue that cannot be written is only lost, not a failure.
    pub(crate) fn write(&mut self, queue: Arc<Queue>, kept: &Kept) {
        self.queue = queue;
        self.last = Instant::now();
        let written = serde_norway::to_string(kept)
            .map_err(|why| why.to_string())
            .and_then(|text| settings::put(&self.file, &text).map_err(|why| why.to_string()));
        if let Err(why) = written {
            log::warn!("queue {}: {why}", self.file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Song;

    fn file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("klang-keep-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("queue.yaml")
    }

    #[test]
    fn a_queue_comes_back_as_it_was_written() {
        let file = file("round");
        let queue = Arc::new(Queue::default());
        let (none, mut keeper) = Keeper::open(file.clone(), queue.clone());
        assert_eq!(none, None);

        let song = Song {
            id: "a".into(),
            title: "Ümlaut: \"#1\"".into(),
            track: Some(3),
            gain: Some(Default::default()),
            ..Song::default()
        };
        let kept = Kept {
            at: Some(0),
            position_s: 63.5,
            songs: vec![song],
        };
        keeper.write(queue.clone(), &kept);
        let (back, _) = Keeper::open(file.clone(), queue);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert_eq!(back, Some(kept));
    }

    #[test]
    fn a_broken_file_is_an_empty_queue() {
        let file = file("broken");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "at: [not, a, number").unwrap();
        let (kept, _) = Keeper::open(file.clone(), Arc::default());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert_eq!(kept, None);
    }

    #[test]
    fn only_a_changed_queue_is_due_at_once() {
        let queue = Arc::new(Queue::default());
        let (_, keeper) = Keeper::open(file("due"), queue.clone());
        assert!(!keeper.due(&queue));
        assert!(keeper.due(&Arc::default()));
    }
}
