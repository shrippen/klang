//! The queue kept over a restart, and those laid aside: a YAML file each. The queue's is
//! rewritten whole when the queue changes, the
//! music pauses or the player closes, and now and then for the position. A file that cannot be
//! read is set aside (`queue.yaml.unreadable`), not written over.
//!
//! ```yaml
//! at: 1
//! position-s: 63.2
//! alike: [2, 3]       # joined because they sound alike
//! next: [1]            # added as "next", still waiting
//! by: person
//! first: 0            # put on at this song
//! songs: [{ id: …, title: …, … }, …]
//! ```
//!
//! `begun.yaml` beside it is a list of the same, newest first.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_norway::{Mapping, Value};

use crate::core::{Begun, Kept, Queue, Unsent};
use crate::favourites::Document;
use crate::later::Noted;
use crate::serverqueue::State;
use crate::{history, settings};

/// How often the position is written while the music plays: what a crash costs.
const EVERY: Duration = Duration::from_secs(30);

/// Ending a file gets that cannot be read.
const ASIDE: &str = "yaml.unreadable";

/// Links followed to a target at most, as the kernel does.
const MOST_LINKS: usize = 40;

/// The file of the queues laid aside, beside the queue's.
const BEGUN_FILE: &str = "begun.yaml";

/// The albums put aside for later, beside the queue's file.
pub(crate) const LATER_FILE: &str = "later.yaml";

/// The plays still to be told to the server, beside the listening log.
pub(crate) const UNSENT_FILE: &str = "unsent.yaml";

/// Whose sound the settings' `dsp` holds, beside the listening log.
const OWNER_FILE: &str = "eq-device.yaml";

/// State of the run, not a setting (`core/device.rs`).
///
/// ```yaml
/// device: sink:…   # whom the sound belongs to
/// last: sink:…     # instead, while it is not known what is open: the one before
/// ```
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SoundOwner {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last: Option<String>,
}

/// Where the owner goes for the settings at `settings`: with the other state; settings
/// from elsewhere (a test) have it beside them.
pub(crate) fn owner_file(settings: &Path) -> PathBuf {
    match settings == settings::path() {
        true => history::path().with_file_name(OWNER_FILE),
        false => settings.with_file_name(OWNER_FILE),
    }
}

/// None: none kept yet.
pub(crate) fn read_owner(file: &Path) -> Option<SoundOwner> {
    read(file)
}

pub(crate) fn write_owner(file: &Path, owner: &SoundOwner) -> Result<(), String> {
    write(file, owner)
}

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
    /// The queues laid aside, as last written.
    begun: Arc<Vec<Begun>>,
}

/// What the last run left.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Left {
    pub(crate) queue: Option<Kept>,
    /// Newest first.
    pub(crate) begun: Vec<Kept>,
}

impl Keeper {
    /// The queues of the last run, as far as they can be read, and who writes them from now on.
    pub(crate) fn open(file: PathBuf, queue: Arc<Queue>) -> (Left, Keeper) {
        let left = Left {
            queue: read(&file),
            begun: read(&file.with_file_name(BEGUN_FILE)).unwrap_or_default(),
        };
        let keeper = Keeper {
            file,
            queue,
            position_s: 0.0,
            last: Instant::now(),
            begun: Arc::default(),
        };
        (left, keeper)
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
        let _ = write(&self.file, kept);
    }

    /// The queues laid aside, if they are others than last written.
    pub(crate) fn write_begun(&mut self, begun: Arc<Vec<Begun>>) {
        if Arc::ptr_eq(&self.begun, &begun) {
            return;
        }
        let kept: Vec<&Kept> = begun.iter().map(Begun::kept).collect();
        let _ = write(&self.file.with_file_name(BEGUN_FILE), &kept);
        self.begun = begun;
    }
}

/// The list of `later.yaml`; none kept yet is empty.
pub(crate) fn read_list(file: &Path) -> Vec<Noted> {
    read(file).unwrap_or_default()
}

pub(crate) fn write_list(file: &Path, list: &[Noted]) -> Result<(), String> {
    write(file, &list)
}

/// `unsent.yaml`; none kept yet is empty. An entry that cannot be read is dropped alone:
/// the others are still told.
pub(crate) fn read_unsent(file: &Path) -> Vec<Unsent> {
    let entries: Vec<Value> = read(file).unwrap_or_default();
    let readable = |entry| {
        serde_norway::from_value(entry)
            .inspect_err(|why| log::warn!("{}: a play dropped: {why}", file.display()))
            .ok()
    };
    entries.into_iter().filter_map(readable).collect()
}

pub(crate) fn write_unsent(file: &Path, plays: &[Unsent]) -> Result<(), String> {
    write(file, &plays)
}

/// `stations.yaml`; none kept yet is empty.
pub(crate) fn read_favourites(file: &Path) -> Document {
    read(file).unwrap_or_default()
}

pub(crate) fn write_favourites(file: &Path, list: &Document) -> Result<(), String> {
    write(file, list)
}

/// `radio-order.yaml`, as the YAML it is; none yet is empty. With one of `lists` that is no
/// list it counts as not readable.
pub(crate) fn read_order(file: &Path, lists: &[&str]) -> Mapping {
    let order: Mapping = read(file).unwrap_or_default();
    let odd = |list: &&str| {
        let value = order.get(*list);
        value.is_some_and(|value| !value.is_sequence() && !value.is_null())
    };
    if !lists.iter().any(odd) {
        return order;
    }
    set_aside(file, "no list where one belongs");
    Mapping::new()
}

pub(crate) fn write_order(file: &Path, order: &Mapping) -> Result<(), String> {
    write(file, order)
}

/// What was kept of the server's queue; none yet is the default.
pub(crate) fn read_state(file: &Path) -> State {
    read(file).unwrap_or_default()
}

pub(crate) fn write_state(file: &Path, state: &State) {
    let _ = write(file, state);
}

/// What is written for `file`: a link (dotfiles) stays a link, so what it points to, there
/// yet or not. One into a folder that is not there (not mounted, say) is not replaced.
fn target(file: &Path) -> Result<PathBuf, String> {
    let link = file.symlink_metadata().is_ok_and(|at| at.is_symlink());
    let why = match std::fs::canonicalize(file) {
        Ok(target) => return Ok(target),
        Err(why) => why,
    };
    if !link {
        return Ok(file.to_path_buf());
    }

    let mut target = file.to_path_buf();
    for _ in 0..MOST_LINKS {
        let Ok(next) = std::fs::read_link(&target) else {
            break;
        };
        // A relative one starts beside the link; an absolute one replaces the path.
        target = target.parent().unwrap_or(Path::new("")).join(next);
    }
    let still = target.symlink_metadata().is_ok_and(|at| at.is_symlink());
    match target.parent() {
        Some(folder) if !still && folder.is_dir() => Ok(target),
        _ => Err(format!("the link leads nowhere: {why}")),
    }
}

/// The error names the file, for the person too.
fn write(file: &Path, value: &impl Serialize) -> Result<(), String> {
    let written = serde_norway::to_string(value)
        .map_err(|why| why.to_string())
        .and_then(|text| settings::put(&target(file)?, &text).map_err(|why| why.to_string()));
    written.map_err(|why| {
        let why = format!("{}: {why}", file.display());
        log::warn!("not written: {why}");
        why
    })
}

/// None: nothing was kept yet, or it cannot be read and is set aside.
fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    parse(file).unwrap_or_else(|why| {
        set_aside(file, &why);
        None
    })
}

fn set_aside(file: &Path, why: &str) {
    log::warn!("queue {} not readable: {why}", file.display());
    let _ = std::fs::rename(file, aside(file));
}

/// Where an unreadable `file` goes: never over one set aside before.
fn aside(file: &Path) -> PathBuf {
    let first = file.with_extension(ASIDE);
    if !first.exists() {
        return first;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |since| since.as_millis());
    file.with_extension(format!("{ASIDE}-{now}"))
}

fn parse<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_norway::from_str(&text).map_err(|why| why.to_string()),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.to_string()),
    }
}

#[cfg(test)]
mod formats;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Song;
    use crate::core::{Input, Sent};

    /// In a folder that is not there yet, as after installing.
    fn file() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("new").join("queue.yaml");
        (dir, file)
    }

    #[test]
    fn a_queue_comes_back_as_it_was_written() {
        let (_dir, file) = file();
        let queue = Arc::new(Queue::default());
        let (none, mut keeper) = Keeper::open(file.clone(), queue.clone());
        assert_eq!(none, Left::default());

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
            alike: vec![0],
            songs: vec![song],
            ..Kept::default()
        };
        keeper.write(queue.clone(), &kept);
        let (back, _) = Keeper::open(file.clone(), queue);
        assert_eq!(back.queue, Some(kept));
    }

    #[test]
    fn queues_laid_aside_come_back_too() {
        let (_dir, file) = file();
        let (_, mut keeper) = Keeper::open(file.clone(), Arc::default());
        let mut core = crate::core::Core::new(crate::core::Tuning {
            loudness: crate::Loudness::Off,
            crossfade_s: 0.0,
            ambience: true,
            dj: settings::Dj::Off,
            dj_mode: Default::default(),
            tempo_button: false,
            skip: None,
        });
        let kept = Kept {
            at: Some(0),
            position_s: 63.5,
            songs: vec![Song::default()],
            ..Kept::default()
        };
        core.step(Input::LayAside(vec![kept.clone()]), Instant::now());
        keeper.write_begun(core.begun());

        let (left, _) = Keeper::open(file.clone(), Arc::default());
        assert_eq!(left.begun, [kept]);
        assert_eq!(left.queue, None);
    }

    #[test]
    fn a_broken_file_is_an_empty_queue() {
        let (_dir, file) = file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "at: [not, a, number").unwrap();
        let (kept, _) = Keeper::open(file.clone(), Arc::default());
        assert_eq!(kept.queue, None);
    }

    /// A later klang's words and one broken entry cost that much, not every play.
    #[test]
    fn plays_not_understood_do_not_lose_the_others() {
        let (_dir, queue) = file();
        let file = queue.with_file_name(UNSENT_FILE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let play = |id: &str, more: &str| {
            format!("- {{ server: s, user: u, song-id: {id}, at: 1{more} }}\n")
        };
        let text = [
            play("a", ", later: 1, sent: { state: a-later-one, more: 2 }"),
            play("b", ", sent: a-later-one"),
            play("c", ", sent: { state: maybe }"),
            "- { song-id: broken }\n".into(),
            "- a-later-one\n".into(),
            play("d", ""),
        ];
        std::fs::write(&file, text.concat()).unwrap();

        let read = read_unsent(&file);
        let read: Vec<_> = read.iter().map(|p| (p.song_id.as_str(), p.sent)).collect();
        let maybe = Sent::Maybe { failed: 0 };
        let never = Sent::Never;
        assert_eq!(
            read,
            [("a", maybe), ("b", maybe), ("c", maybe), ("d", never)]
        );
        assert!(file.exists(), "set aside");
    }

    /// What a later klang writes and this one does not know: the queue is still there.
    #[test]
    fn a_queue_with_unknown_words_comes_back() {
        let (_dir, file) = file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = "at: 0\ninvited: [{ at: 1, why: a-later-one }]\nguests: a-later-one\n\
                    by: a-later-one\nrepeat: a-later-one\nsongs: [{ id: a }, { id: b }]\n";
        std::fs::write(&file, text).unwrap();
        let (left, _) = Keeper::open(file.clone(), Arc::default());
        let kept = left.queue.expect("read");

        assert_eq!(kept.songs.len(), 2);
        let why: Vec<_> = kept.invited.iter().map(|one| one.why.name()).collect();
        assert_eq!(why, ["other"]);
    }

    #[test]
    fn only_news_is_due() {
        let queue = Arc::new(Queue::default());
        let (_dir, path) = file();
        let (_, mut keeper) = Keeper::open(path, queue.clone());
        assert!(!keeper.due(&queue, 0.0));
        assert!(keeper.due(&Arc::default(), 0.0), "another queue");
        assert!(!keeper.due(&queue, 5.0), "a little further on");

        keeper.last -= EVERY;
        assert!(keeper.due(&queue, 5.0), "long not written");
        assert!(!keeper.due(&queue, 0.0), "silent: nothing new to write");
    }

    #[test]
    fn an_unreadable_file_is_set_aside_not_written_over() {
        let (_dir, file) = file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, [0xff, 0xfe]).unwrap();
        let (kept, mut keeper) = Keeper::open(file.clone(), Arc::default());
        keeper.write(Arc::default(), &Kept::default());
        let aside = std::fs::read(file.with_extension(ASIDE));
        assert_eq!(kept.queue, None);
        assert_eq!(aside.unwrap(), [0xff, 0xfe]);
    }

    /// Every shape in the queue's choices, which `begun.yaml` keeps the same way.
    #[test]
    fn a_choice_of_any_shape_keeps_the_queue() {
        let shapes = [
            "a-later-one",
            "5",
            "~",
            "[1, 2]",
            "{ a: 1 }",
            "!x y",
            "!x { a: 1 }",
            "!x [1]",
            "!x { a: !y [!z 1] }",
        ];
        let fields = [
            ("guests: ?", "never"),
            ("by: ?", "mode"),
            ("repeat: ?", "off"),
            ("invited: [{ at: 0, why: ? }]", "other"),
        ];
        let read = |yaml: String| {
            let text = format!("{yaml}\nsongs: [{{ id: a }}]\n");
            serde_norway::from_str::<Kept>(&text).map_err(|why| why.to_string())
        };

        let mut wrong = Vec::new();
        for (field, usual) in fields {
            let expected = read(field.replace('?', usual)).expect("the default");
            for shape in shapes {
                let yaml = field.replace('?', shape);
                if read(yaml.clone()).as_ref() != Ok(&expected) {
                    wrong.push(yaml);
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The first one may still be wanted back.
    #[test]
    fn a_second_unreadable_file_does_not_replace_the_first() {
        let (_dir, file) = file();
        let folder = file.parent().unwrap();
        std::fs::create_dir_all(folder).unwrap();
        for broken in [[0xff, 0xfe], [0xfe, 0xff]] {
            std::fs::write(&file, broken).unwrap();
            let _ = Keeper::open(file.clone(), Arc::default());
        }

        assert_eq!(
            std::fs::read(file.with_extension(ASIDE)).unwrap(),
            [0xff, 0xfe]
        );
        let files = std::fs::read_dir(folder).unwrap();
        let kept: Vec<_> = files
            .map(|one| std::fs::read(one.unwrap().path()).unwrap())
            .collect();
        assert!(kept.contains(&vec![0xfe, 0xff]), "{kept:?}");
    }
}
