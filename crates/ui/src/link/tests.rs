use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use klang_daemon::{Scratch, serve_scratch};
use klang_wire::Show;
use klang_wire::{
    Command, Kind, Lines, Live, Load, Outcome, Past, Property, Query, Reply, ToService, ToWindow,
    Transport, Update, Write as Change, send,
};

use super::Link;

const TIMEOUT: Duration = Duration::from_secs(30);

/// A link whose other end the test plays.
const RAISE: Update = Update::Raise {
    token: None,
    show: Show::Window,
};

fn linked() -> (Link, UnixStream) {
    let (window, theirs) = UnixStream::pair().unwrap();
    (Link::over(window).unwrap(), theirs)
}

fn tell(to: &mut UnixStream, update: Update) {
    send(to, &ToWindow::Update(update)).unwrap();
}

fn answer(to: &mut UnixStream, id: u32, reply: Reply) {
    send(to, &ToWindow::Reply { id, reply }).unwrap();
}

/// Polls until something comes.
fn next(link: &mut Link) -> Vec<Update> {
    let start = Instant::now();
    loop {
        let updates = link.poll();
        if !updates.is_empty() || start.elapsed() > TIMEOUT {
            return updates;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn trouble(updates: &[Update]) -> usize {
    let one = |update: &&Update| matches!(update, Update::Trouble(_));
    updates.iter().filter(one).count()
}

#[test]
fn an_update_during_an_ask_comes_with_the_next_poll_and_once() {
    let (mut link, mut theirs) = linked();
    tell(&mut theirs, RAISE);
    answer(&mut theirs, 1, Reply::Id(7));
    tell(&mut theirs, Update::Quit);

    assert_eq!(link.ask(Query::Settings), Some(Reply::Id(7)));
    let mut updates = next(&mut link);
    while updates.len() < 2 {
        updates.extend(next(&mut link));
    }
    assert_eq!(updates, [RAISE, Update::Quit]);
    assert!(link.poll().is_empty(), "told twice");
}

#[test]
fn a_late_reply_is_not_taken_for_the_next_one() {
    let (mut link, mut theirs) = linked();
    assert_eq!(
        link.ask_within(Query::Settings, Duration::from_millis(10)),
        None
    );
    answer(&mut theirs, 1, Reply::Id(1));
    answer(&mut theirs, 2, Reply::Id(2));
    assert_eq!(link.ask(Query::Settings), Some(Reply::Id(2)));
}

/// The stream ends while the window waits: the ask returns at once, the next poll says why,
/// and later asks do not wait.
#[test]
fn the_end_of_the_stream_ends_an_ask() {
    let (mut link, theirs) = linked();
    let service = std::thread::spawn(move || {
        let mut lines = Lines::new(theirs);
        lines.read::<ToService>().unwrap();
    });
    let start = Instant::now();
    assert_eq!(link.ask(Query::Settings), None);
    assert_eq!(link.ask(Query::Settings), None);
    link.send(Command::Transport(Transport::Pause));
    service.join().unwrap();

    assert!(start.elapsed() < TIMEOUT);
    assert_eq!(trouble(&link.poll()), 1);
    assert!(link.poll().is_empty(), "said twice");
}

/// The person closes the message or presses "Connect": the reason comes again.
#[test]
fn a_start_on_a_dead_link_says_why_again() {
    let (mut link, theirs) = linked();
    drop(theirs);
    assert_eq!(trouble(&next(&mut link)), 1);

    link.send(Command::Start);
    assert_eq!(trouble(&link.poll()), 1);
}

/// The window calls `start` before its first poll: the cause must outlast it.
#[test]
fn a_link_that_never_was_keeps_its_cause() {
    let mut link = Link::dead("too many open files");
    link.send(Command::Start);
    link.load(Load::Past(Past::History));
    for update in link.poll() {
        let (Update::Trouble(why)
        | Update::Loaded {
            outcome: Outcome::Failed(why),
            ..
        }) = &update
        else {
            panic!("{update:?}");
        };
        assert!(why.contains("too many open files"), "{update:?}");
    }
}

/// A page that loads must not stay empty without a word: its load fails, with the reason.
#[test]
fn a_load_on_a_dead_link_fails_with_the_reason() {
    let (mut link, theirs) = linked();
    drop(theirs);
    next(&mut link);

    let first = link.load(Load::Past(Past::History));
    let second = link.load(Load::Write(Change::Delete { id: "p".into() }));
    assert!(first > 0 && second > 0 && first != second);

    // Some places name the reason only above the page: it is said there too.
    let updates = link.poll();
    assert!(trouble(&updates) > 0, "no trouble");
    let ends: Vec<_> = updates
        .into_iter()
        .filter_map(|update| match update {
            Update::Loaded {
                id,
                kind,
                outcome: Outcome::Failed(why),
            } => Some((id, kind, why)),
            _ => None,
        })
        .collect();
    let why = super::GONE.to_string();
    let expected = [
        (first, Kind::History, why.clone()),
        (second, Kind::ToPlaylist, why),
    ];
    assert_eq!(ends, expected);
}

#[test]
fn a_broken_line_ends_the_link() {
    let (mut link, mut theirs) = linked();
    theirs.write_all(b"hunter2\n").unwrap();
    let updates = next(&mut link);
    assert_eq!(trouble(&updates), 1);
    assert!(!format!("{updates:?}").contains("hunter2"));
}

/// A miss asks once; the report fills the map, and a picture gone from the cache is asked
/// for again.
#[test]
fn a_cover_is_asked_once_and_then_known() {
    let (mut link, mut theirs) = linked();
    assert_eq!(link.cover("a", 64), "");
    assert_eq!(link.cover("a", 64), "");
    assert_eq!(link.cover("a", 0), "");
    link.send(Command::Transport(Transport::Pause));

    let mut asked = Lines::new(theirs.try_clone().unwrap());
    let wanted = Command::Cover {
        id: "a".into(),
        size: 64,
    };
    let first = asked.read::<ToService>().unwrap();
    assert_eq!(first, Some(ToService::Do(wanted.clone())));
    let second = asked.read::<ToService>().unwrap();
    assert_eq!(
        second,
        Some(ToService::Do(Command::Transport(Transport::Pause)))
    );

    let file = std::env::temp_dir().join(format!("klang link {}", std::process::id()));
    std::fs::write(&file, "x").unwrap();
    let url = format!("file://{}", file.display()).replace(' ', "%20");
    tell(
        &mut theirs,
        Update::Cover {
            id: "a".into(),
            size: 64,
            url: url.clone(),
        },
    );
    assert_eq!(next(&mut link).len(), 1);
    assert_eq!(link.cover("a", 64), url);

    std::fs::remove_file(&file).unwrap();
    assert_eq!(link.cover("a", 64), "");
    let again = asked.read::<ToService>().unwrap();
    assert_eq!(again, Some(ToService::Do(wanted)));
}

/// A failed cover is asked for again only after a new start.
#[test]
fn a_failed_cover_waits_for_a_new_start() {
    let (mut link, mut theirs) = linked();
    link.cover("a", 64);
    let failed = Update::Cover {
        id: "a".into(),
        size: 64,
        url: String::new(),
    };
    tell(&mut theirs, failed);
    next(&mut link);
    link.cover("a", 64);
    link.send(Command::Start);
    link.cover("a", 64);

    let mut asked = Lines::new(theirs);
    let mut all = Vec::new();
    for _ in 0..3 {
        all.push(asked.read::<ToService>().unwrap().unwrap());
    }
    let wanted = ToService::Do(Command::Cover {
        id: "a".into(),
        size: 64,
    });
    assert_eq!(all, [wanted.clone(), ToService::Do(Command::Start), wanted]);
}

/// The whole wire with a real core: what plays is on disk once the window is gone.
#[cfg(feature = "demo")]
#[test]
fn closing_the_link_ends_the_service_and_keeps_the_queue() {
    use klang_wire::{After, Found, Play};

    let dir = std::env::temp_dir().join(format!("klang-link-queue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (window, theirs) = UnixStream::pair().unwrap();
    let service = serve_scratch(&dir, Scratch::Demo).unwrap();
    service.attach(theirs).unwrap();
    let service = service.close();
    let mut link = Link::over(window).unwrap();

    link.send(Command::Start);
    let loaded = link.ask(Query::Load(Load::BySound(klang_wire::BySound::Catalog {
        count: 3,
    })));
    assert!(matches!(loaded, Some(Reply::Id(_))), "{loaded:?}");
    let catalog = wait_for(&mut link, Property::Library(Found::Catalog), "\"id\"");
    let songs: serde_json::Value = serde_json::from_str(&catalog).unwrap();
    let id = songs[0]["id"].as_str().unwrap().to_string();
    link.send(Command::Play(Play::List {
        ids: vec![id.clone()],
        fade: 0.0,
        after: After::Stop,
    }));
    wait_for(&mut link, Property::Player(klang_wire::Live::Queue), &id);

    drop(link);
    // The queue is written once the service is gone.
    service.join().unwrap();
    let kept = std::fs::read_to_string(dir.join("queue.yaml"));
    let _ = std::fs::remove_dir_all(dir);
    assert!(kept.is_ok_and(|kept| kept.contains(&id)));
}

/// The daemon is built here without its `cfg(test)`: whose sound card and folders its core
/// uses hangs on who made it (`Whose` in `crates/daemon/src/core/opening.rs`), or a test run
/// plays on the sound card and writes the person's cache. The device named has no output, so
/// a lost guard would show in the settings.
#[cfg(feature = "demo")]
#[test]
fn a_scratch_service_keeps_to_the_silent_device_and_its_folder() {
    let dir = std::env::temp_dir().join(format!("klang-link-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (window, theirs) = UnixStream::pair().unwrap();
    let service = serve_scratch(&dir, Scratch::Demo).unwrap();
    service.attach(theirs).unwrap();
    let service = service.close();
    let mut link = Link::over(window).unwrap();

    link.set_setting("output.device".into(), "\"alsa:klang-test\"".into());
    link.send(Command::Start);
    let settings = link.ask(Query::Settings);
    let own_files = dir.join("demo").exists();
    drop(link);
    service.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);

    let Some(Reply::Json(json)) = settings else {
        panic!("{settings:?}");
    };
    let settings: serde_json::Value = serde_json::from_str(json.text()).unwrap();
    assert_eq!(settings["output"]["device"], "alsa:null");
    assert!(own_files, "the demo's files are not in the scratch folder");
}

/// Polls until the property holds `part`.
#[cfg(feature = "demo")]
fn wait_for(link: &mut Link, property: klang_wire::Property, part: &str) -> String {
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        for update in link.poll() {
            match update {
                Update::Set {
                    property: told,
                    value,
                } if told == property && value.text().contains(part) => {
                    return value.text().to_string();
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no {property:?} with {part}");
}

fn volume(settings: &str) -> Option<f64> {
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap();
    settings["output"]["volume"].as_f64()
}

/// A slider that is dragged reads the settings back: they hold each step at once, and what
/// the next poll brings is the last step, not an older one that would pull it back.
#[test]
fn a_setting_is_there_when_the_call_returns() {
    let dir = std::env::temp_dir().join(format!("klang-link-setting-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (window, theirs) = UnixStream::pair().unwrap();
    let service = serve_scratch(&dir, Scratch::Servers).unwrap();
    service.attach(theirs).unwrap();
    let service = service.close();
    let mut link = Link::over(window).unwrap();

    let set = |link: &mut Link, to: &str| match link.set_setting("output.volume".into(), to.into())
    {
        Some(Reply::Json(json)) => volume(json.text()),
        _ => None,
    };
    assert_eq!(set(&mut link, "0.25"), Some(0.25));
    assert_eq!(set(&mut link, "0.5"), Some(0.5));

    let polled: Vec<_> = link
        .poll()
        .into_iter()
        .filter_map(|update| match update {
            Update::Set {
                property: Property::Player(Live::Settings),
                value,
            } => volume(value.text()),
            _ => None,
        })
        .collect();
    drop(link);
    service.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(polled, [0.5]);
}
