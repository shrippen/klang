//! One window after another on a service that plays on.

use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use klang_wire::Show;
#[cfg(feature = "demo")]
use klang_wire::{BySound, Endless, Feed, Found, Live, Load, Past, Play, Property, Shelves, What};
use klang_wire::{Command, Lines, Query, Reply, ToService, ToWindow, Update, send};

use super::served;
#[cfg(feature = "demo")]
use super::window_gone;
use crate::core::{Core, Scratch};
use crate::ledger::Ledger;
use crate::service::{Attached, Hangup, Notice, Service, Sounding, Teller, Writer, serve};

/// Generous: a loaded machine.
const TIMEOUT: Duration = Duration::from_secs(60);

/// A window's end.
struct Window {
    to: UnixStream,
    from: Lines<UnixStream>,
    last: u32,
}

impl Window {
    fn open(service: &Service) -> Window {
        let (to, theirs) = UnixStream::pair().unwrap();
        service.attach(theirs).unwrap();
        Window::over(to)
    }

    fn over(to: UnixStream) -> Window {
        to.set_read_timeout(Some(TIMEOUT)).unwrap();
        let from = Lines::new(to.try_clone().unwrap());
        Window { to, from, last: 0 }
    }

    fn read(&mut self) -> ToWindow {
        self.from.read().unwrap().expect("the stream ended")
    }

    /// The reply to `query`, and the updates that came before it.
    fn ask(&mut self, query: Query) -> (Vec<Update>, Reply) {
        self.last += 1;
        let id = self.last;
        send(&mut self.to, &ToService::Ask { id, query }).unwrap();
        let mut before = Vec::new();
        loop {
            match self.read() {
                ToWindow::Update(update) => before.push(update),
                ToWindow::Reply { id: got, reply } if got == id => return (before, reply),
                ToWindow::Reply { .. } | ToWindow::Welcome { .. } | ToWindow::Taken => {}
            }
        }
    }

    /// The updates up to now: all that was sent has been carried out.
    fn settled(&mut self) -> Vec<Update> {
        self.ask(Query::Settings).0
    }

    fn leave(self) {
        self.to.shutdown(Shutdown::Both).unwrap();
    }
}

fn demo(dir: &std::path::Path) -> Service {
    let dir: PathBuf = dir.to_path_buf();
    let open = move || {
        #[cfg(feature = "demo")]
        let library = Scratch::Demo;
        #[cfg(not(feature = "demo"))]
        let library = Scratch::Servers;
        Core::scratch(&dir, library)
    };
    serve(open, |_| {}).unwrap()
}

fn troubles(updates: &[Update]) -> Vec<&str> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Trouble(why) if !why.is_empty() => Some(why.as_str()),
            _ => None,
        })
        .collect()
}

#[cfg(feature = "demo")]
const STATUS: Property = Property::Player(Live::Status);

/// What `update` sets `property` to.
#[cfg(feature = "demo")]
fn value(update: &Update, property: Property) -> Option<serde_json::Value> {
    match update {
        Update::Set { property: p, value } if *p == property => {
            serde_json::from_str(value.text()).ok()
        }
        _ => None,
    }
}

#[cfg(feature = "demo")]
impl Window {
    fn send(&mut self, command: Command) {
        send(&mut self.to, &ToService::Do(command)).unwrap();
    }

    /// The first status that is `wanted`.
    fn status(&mut self, wanted: impl Fn(&serde_json::Value) -> bool) -> serde_json::Value {
        let start = Instant::now();
        while start.elapsed() < TIMEOUT {
            let ToWindow::Update(update) = self.read() else {
                continue;
            };
            if let Some(status) = value(&update, STATUS).filter(&wanted) {
                return status;
            }
        }
        panic!("no such status");
    }

    /// Starts, and puts on the first of two songs; both ids.
    fn put_on(&mut self) -> (String, String) {
        self.send(Command::Start);
        self.ask(Query::Load(Load::BySound(BySound::Catalog { count: 3 })));
        let catalog = loop {
            let ToWindow::Update(update) = self.read() else {
                continue;
            };
            if let Some(songs) = value(&update, Property::Library(Found::Catalog)) {
                break songs;
            }
        };
        let id = |at: usize| catalog[at]["id"].as_str().unwrap().to_string();
        self.send(Command::Play(Play::List {
            ids: vec![id(0)],
            fade: 0.0,
            after: klang_wire::After::Stop,
        }));
        self.status(|status| status["song"]["id"] == id(0).as_str());
        (id(0), id(1))
    }
}

/// How far into the song, in seconds, before the window leaves.
#[cfg(feature = "demo")]
const HEARD_S: f64 = 0.5;

/// The second window is told how things are, without asking the servers, and the same
/// player plays on.
#[cfg(feature = "demo")]
#[test]
fn a_second_window_gets_the_state_and_the_music_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    let (a, _) = first.put_on();
    let heard = first.status(|status| status["position"].as_f64() > Some(HEARD_S));
    first.leave();

    let mut second = Window::open(&service);
    let told = second.settled();
    let of = |property| told.iter().find_map(|update| value(update, property));
    let queue = of(Property::Player(Live::Queue)).expect("no queue");
    assert_eq!(queue["entries"][0]["song"]["id"], a.as_str());
    assert_eq!(of(STATUS).expect("no status")["song"]["id"], a.as_str());
    assert!(of(Property::Player(Live::Connection)).is_some());
    let ready = |update: &Update| matches!(update, Update::Ready { ready: true, .. });
    assert!(told.iter().any(ready), "{told:?}");

    second.send(Command::Start);
    let after = second.settled();
    let anew = |update: &Update| {
        matches!(update, Update::Ready { .. })
            || value(update, Property::Player(Live::Connection)).is_some()
    };
    assert!(!after.iter().any(anew), "{after:?}");
    let before = heard["position"].as_f64().unwrap();
    second.status(|status| {
        status["song"]["id"] == a.as_str() && status["position"].as_f64() > Some(before + HEARD_S)
    });

    // The service writes into the folder until it has ended.
    drop(second);
    window_gone(service.close());
}

/// Long enough for some levels of a song that plays.
#[cfg(feature = "demo")]
const SOME_LEVELS: Duration = Duration::from_millis(500);

/// What came in a while of music: how many levels, and how many samples.
#[cfg(feature = "demo")]
fn heard_for_a_while(window: &mut Window) -> (usize, usize) {
    std::thread::sleep(SOME_LEVELS);
    let told = window.settled();
    let count = |wanted: fn(&Update) -> bool| told.iter().filter(|u| wanted(u)).count();
    (
        count(|u| matches!(u, Update::Levels(_))),
        count(|u| matches!(u, Update::Wave(_))),
    )
}

/// The samples go only to a window that asked, only while it asks.
#[cfg(feature = "demo")]
#[test]
fn samples_are_sent_only_while_the_window_asks() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    first.put_on();

    let (levels, waves) = heard_for_a_while(&mut first);
    assert!(levels > 0 && waves == 0, "unasked: {levels} {waves}");

    first.send(Command::Wave(Feed::On));
    first.settled();
    let (_, waves) = heard_for_a_while(&mut first);
    assert!(waves > 0);

    first.send(Command::Wave(Feed::Off));
    first.settled();
    let (levels, waves) = heard_for_a_while(&mut first);
    assert!(levels > 0 && waves == 0, "after off: {levels} {waves}");

    // The next window has not asked.
    first.send(Command::Wave(Feed::On));
    first.leave();
    let mut second = Window::open(&service);
    second.settled();
    let (levels, waves) = heard_for_a_while(&mut second);
    assert!(levels > 0 && waves == 0, "next window: {levels} {waves}");

    // The service writes into the folder until it has ended.
    drop(second);
    window_gone(service.close());
}

#[cfg(feature = "demo")]
#[test]
fn a_start_does_not_connect_again_and_a_reconnect_does() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    first.send(Command::Start);
    first.settled();
    first.leave();

    let mut second = Window::open(&service);
    second.settled();
    let connection = |updates: &[Update]| {
        let property = Property::Player(Live::Connection);
        updates.iter().any(|u| value(u, property).is_some())
    };
    second.send(Command::Start);
    assert!(!connection(&second.settled()), "a start connected again");
    second.send(Command::Reconnect);
    assert!(connection(&second.settled()), "a reconnect did not connect");

    // The service writes into the folder until it has ended.
    drop(second);
    window_gone(service.close());
}

#[cfg(feature = "demo")]
fn scene(part: &str) -> Command {
    Command::Play(Play::Scene {
        parts: vec![serde_json::json!({ "id": part })],
        fade: 0.0,
    })
}

/// The mode's scene ends with its window: the queue's song comes back.
#[cfg(feature = "demo")]
#[test]
fn the_end_of_the_stream_ends_a_scene() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    let (a, b) = first.put_on();
    first.send(scene(&b));
    first.status(|status| status["song"]["id"] == b.as_str());
    first.leave();

    let mut second = Window::open(&service);
    second.status(|status| status["song"]["id"] == a.as_str());

    // The service writes into the folder until it has ended.
    drop(second);
    window_gone(service.close());
}

/// Long enough for a scene asked for to sound.
#[cfg(feature = "demo")]
const SCENE_SOUNDS: Duration = Duration::from_secs(4);

/// The window goes before the player has even said that the scene is on.
#[cfg(feature = "demo")]
#[test]
fn a_scene_asked_for_at_the_very_end_ends_too() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    let (a, b) = first.put_on();
    first.send(scene(&b));
    first.leave();

    let mut second = Window::open(&service);
    std::thread::sleep(SCENE_SOUNDS);
    let told = second.settled();
    let status = told.iter().rev().find_map(|u| value(u, STATUS));
    assert_eq!(status.expect("no status")["song"]["id"], a.as_str());

    // The service writes into the folder until it has ended.
    drop(second);
    window_gone(service.close());
}

/// Loads under way when their window leaves run for nobody: no report, no property, not even
/// "replaced". The radio among them starts all the same.
#[cfg(feature = "demo")]
#[test]
fn what_a_gone_window_loaded_is_not_told_to_the_next() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    first.send(Command::Start);
    first.ask(Query::Load(Load::Past(Past::History { years: Vec::new() })));
    first.ask(Query::Load(Load::Genres));
    first.ask(Query::Load(Load::Endless(Endless::Radio {
        what: What::Album,
        id: "harbour-lights".into(),
    })));
    first.leave();

    let mut second = Window::open(&service);
    let mut told = second.ask(Query::Load(Load::Genres)).0;
    let own = second.last;
    let (mut radio, mut reported) = (false, false);
    while !(radio && reported) {
        let ToWindow::Update(update) = second.read() else {
            continue;
        };
        radio |= value(&update, STATUS).is_some_and(|status| !status["song"].is_null());
        reported |=
            matches!(&update, Update::Loaded { kind, .. } if *kind == klang_wire::Kind::Genres);
        told.push(update);
    }
    let (rest, _) = second.ask(Query::Load(Load::Albums(Shelves::Picks)));
    told.extend(rest);

    let reports: Vec<_> = told
        .iter()
        .filter_map(|update| match update {
            Update::Loaded { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    let history = Property::Library(Found::History);
    let brought = told.iter().any(|u| value(u, history).is_some());
    assert_eq!(reports, [klang_wire::Kind::Genres], "asked: {own}");
    assert!(!brought, "history of a gone window");

    // The service writes into the folder until it has ended.
    drop(second);
    window_gone(service.close());
}

/// Long enough for the service to have looked at its core without a window.
const UNWATCHED: Duration = Duration::from_millis(500);

/// A trouble nobody saw is told to the next window, and only to that one.
#[test]
fn a_trouble_said_without_a_window_reaches_the_next_once() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.yaml"), "output: [").unwrap();
    let files = dir.path().to_path_buf();
    let service = serve(move || Core::scratch(&files, Scratch::Servers), |_| {}).unwrap();
    std::thread::sleep(UNWATCHED);

    let mut first = Window::open(&service);
    let told = first.settled();
    first.leave();
    let mut second = Window::open(&service);
    let again = second.settled();

    assert_eq!(troubles(&told).len(), 1, "{told:?}");
    assert!(troubles(&again).is_empty(), "{again:?}");
}

/// Once closed, the service stays for the window it has, then ends and keeps the queue.
#[cfg(feature = "demo")]
#[test]
fn closing_the_handle_ends_the_service_after_its_last_window() {
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut window = Window::open(&service);
    let thread = service.close();
    let (a, _) = window.put_on();
    window.leave();
    window_gone(thread);
    let kept = std::fs::read_to_string(dir.path().join("queue.yaml"));
    assert!(kept.is_ok_and(|kept| kept.contains(&a)));
}

/// Quitting during a scene keeps the second the queue's song waits at.
#[cfg(feature = "demo")]
#[test]
fn a_quit_during_a_scene_keeps_the_queues_second() {
    const KEPT_S: f64 = 2.0;
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut window = Window::open(&service);
    let thread = service.close();
    let (_, b) = window.put_on();
    window.status(|status| status["position"].as_f64() > Some(KEPT_S));
    window.send(scene(&b));
    window.status(|status| status["song"]["id"] == b.as_str());
    window.leave();
    window_gone(thread);

    let kept = std::fs::read_to_string(dir.path().join("queue.yaml")).unwrap();
    let second = kept
        .lines()
        .find_map(|line| line.strip_prefix("position-s: "));
    let second: f64 = second.expect("no second").parse().unwrap();
    assert!(second >= KEPT_S, "kept at {second}");
}

/// A window that never reads holds up the next only until it ends its own stream.
#[test]
fn a_hung_window_does_not_hold_up_its_successor() {
    const ASKS: u32 = 2000;
    let dir = tempfile::tempdir().unwrap();
    let (mut hung, thread) = served(dir.path());
    for id in 1..=ASKS {
        let query = Query::Settings;
        send(&mut hung, &ToService::Ask { id, query }).unwrap();
    }
    hung.shutdown(Shutdown::Write).unwrap();
    super::window_gone(thread);

    let service = demo(dir.path());
    let mut first = Window::open(&service);
    for _ in 0..ASKS {
        send(
            &mut first.to,
            &ToService::Ask {
                id: 0,
                query: Query::Settings,
            },
        )
        .unwrap();
    }
    let mut second = Window::open(&service);
    first.to.shutdown(Shutdown::Write).unwrap();
    second.settled();
}

/// A second window waits its turn.
#[test]
fn a_second_stream_waits_for_the_first_to_end() {
    const SOON: Duration = Duration::from_millis(300);
    let dir = tempfile::tempdir().unwrap();
    let service = demo(dir.path());
    let mut first = Window::open(&service);
    first.settled();
    let mut second = Window::open(&service);
    let query = Query::Settings;
    send(&mut second.to, &ToService::Ask { id: 1, query }).unwrap();
    second.to.set_read_timeout(Some(SOON)).unwrap();
    assert!(
        second.from.read::<ToWindow>().is_err(),
        "served beside the first"
    );

    first.leave();
    second.to.set_read_timeout(Some(TIMEOUT)).unwrap();
    while !matches!(second.read(), ToWindow::Reply { .. }) {}
}

#[test]
fn a_core_that_panics_ends_the_stream() {
    let (tell, heard) = channel();
    let tell = move |notice| {
        let _ = tell.send(notice);
    };
    let service = serve(|| panic!("no core, on purpose"), tell).unwrap();
    assert_eq!(heard.recv_timeout(TIMEOUT), Ok(Notice::Gone));
    let mut window = Window::open(&service);
    assert_eq!(window.from.read::<ToWindow>(), Ok(None));
    let start = Instant::now();
    let mut late = Window::open(&service);
    assert_eq!(late.from.read::<ToWindow>(), Ok(None));
    assert!(start.elapsed() < TIMEOUT);
}

/// A service whose notices the test hears.
fn hosted(dir: &std::path::Path, owed: Vec<Update>) -> (Service, Receiver<Notice>) {
    let dir = dir.to_path_buf();
    let open = move || {
        let mut core = Core::scratch(&dir, Scratch::Servers);
        owed.into_iter().for_each(|update| core.owe(update));
        core
    };
    let (tell, heard) = channel();
    let tell = move |notice| {
        let _ = tell.send(notice);
    };
    (serve(open, tell).unwrap(), heard)
}

/// As the session bus asks without a window: the host has to act, no window can.
#[test]
fn a_raise_and_a_quit_without_a_window_reach_the_host() {
    let dir = tempfile::tempdir().unwrap();
    let raise = Update::Raise {
        show: Show::Window,
        token: Some("t1".into()),
    };
    let (service, heard) = hosted(dir.path(), vec![raise, Update::Quit]);
    let notices = [(); 2].map(|()| heard.recv_timeout(TIMEOUT));
    drop(service);
    assert_eq!(
        notices,
        [
            Ok(Notice::Raise(Some("t1".into()), Show::Window)),
            Ok(Notice::Quit)
        ]
    );
}

#[test]
fn a_windows_quit_is_told_to_it_and_to_the_host() {
    let dir = tempfile::tempdir().unwrap();
    let (service, heard) = hosted(dir.path(), Vec::new());
    let mut window = Window::open(&service);
    send(&mut window.to, &ToService::Do(Command::Quit)).unwrap();
    let told = window.settled();
    window.leave();
    let notice = heard.recv_timeout(TIMEOUT);
    drop(service);
    assert!(told.contains(&Update::Quit), "{told:?}");
    assert_eq!(notice, Ok(Notice::Quit));
}

/// The open window may be closing: the host must know it was asked for.
#[test]
fn a_raise_with_a_window_is_told_to_it_and_to_the_host() {
    let (tell, heard) = channel();
    let mut teller = Teller {
        tell: Box::new(move |notice| {
            let _ = tell.send(notice);
        }),
        sounding: Sounding::Off,
    };
    let (window, theirs) = UnixStream::pair().unwrap();
    let outgoing = Writer::start(theirs.try_clone().unwrap()).unwrap();
    let attached = Attached {
        requests: channel().1,
        outgoing,
        _hangup: Hangup(theirs),
    };
    let raise = Update::Raise {
        show: Show::Window,
        token: Some("t1".into()),
    };

    super::super::tell(&mut Ledger::default(), &attached, &teller, raise.clone());
    teller.tell = Box::new(|_| {});
    let mut window = Window::over(window);
    assert_eq!(window.read(), ToWindow::Update(raise));
    assert_eq!(
        heard.try_recv(),
        Ok(Notice::Raise(Some("t1".into()), Show::Window))
    );
}
