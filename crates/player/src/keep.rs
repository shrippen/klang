//! The queue kept over a restart: one YAML file, rewritten whole when the queue changes, the
//! music pauses or the player closes, and now and then for the position. A file that cannot be
//! read is set aside (`queue.yaml.unreadable`), not written over.
//!
//! ```yaml
//! at: 1
//! position-s: 63.2
//! songs: [{ id: …, title: …, … }, …]
//! ```

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::core::{Kept, Queue};
use crate::{history, settings};

/// How often the position is written while the music plays: what a crash costs.
const EVERY: Duration = Duration::from_secs(30);

/// Ending a file gets that cannot be read.
const ASIDE: &str = "yaml.unreadable";

/// Where the app keeps the person's queue: beside the listening log.
pub fn path() -> PathBuf {
    history::path().with_file_name("queue.yaml")
}

pub(crate) struct Keeper {
    file: PathBuf,
    /// The queue last written, to tell a new one by its address.
    queue: Arc<Queue>,
    position_s: f64,
    last: Instant,
}

impl Keeper {
    /// The queue of the last run, if one can be read, and who writes it from now on.
    pub(crate) fn open(file: PathBuf, queue: Arc<Queue>) -> (Option<Kept>, Keeper) {
        let kept = read(&file).unwrap_or_else(|why| {
            log::warn!("queue {} not readable: {why}", file.display());
            let _ = std::fs::rename(&file, file.with_extension(ASIDE));
            None
        });
        let keeper = Keeper {
            file,
            queue,
            position_s: 0.0,
            last: Instant::now(),
        };
        (kept, keeper)
    }

    /// Whether there is something to write: another queue at once, the position now and then.
    pub(crate) fn due(&self, queue: &Arc<Queue>, position_s: f64) -> bool {
        let moved = position_s != self.position_s;
        !Arc::ptr_eq(&self.queue, queue) || (moved && self.last.elapsed() >= EVERY)
    }

    /// A queue that cannot be written is only lost, not a failure.
    pub(crate) fn write(&mut self, queue: Arc<Queue>, kept: &Kept) {
        self.queue = queue;
        self.position_s = kept.position_s;
        self.last = Instant::now();
        let written = serde_norway::to_string(kept)
            .map_err(|why| why.to_string())
            .and_then(|text| settings::put(&self.file, &text).map_err(|why| why.to_string()));
        if let Err(why) = written {
            log::warn!("queue {}: {why}", self.file.display());
        }
    }
}

/// None: nothing was kept yet.
fn read(file: &Path) -> Result<Option<Kept>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_norway::from_str(&text).map_err(|why| why.to_string()),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.to_string()),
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
    fn only_news_is_due() {
        let queue = Arc::new(Queue::default());
        let (_, mut keeper) = Keeper::open(file("due"), queue.clone());
        assert!(!keeper.due(&queue, 0.0));
        assert!(keeper.due(&Arc::default(), 0.0), "another queue");
        assert!(!keeper.due(&queue, 5.0), "a little further on");

        keeper.last -= EVERY;
        assert!(keeper.due(&queue, 5.0), "long not written");
        assert!(!keeper.due(&queue, 0.0), "silent: nothing new to write");
    }

    #[test]
    fn an_unreadable_file_is_set_aside_not_written_over() {
        let file = file("aside");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, [0xff, 0xfe]).unwrap();
        let (kept, mut keeper) = Keeper::open(file.clone(), Arc::default());
        keeper.write(Arc::default(), &Kept::default());
        let aside = std::fs::read(file.with_extension(ASIDE));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert_eq!(kept, None);
        assert_eq!(aside.unwrap(), [0xff, 0xfe]);
    }
}
