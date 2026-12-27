//! `klangd` as a program: the real binary, always the demo library, into the silent device,
//! on no bus, with every folder and the socket in a folder of the test.

#![cfg(feature = "demo")]

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use klang_wire::{
    After, BySound, Command as Ask, Found, Lines, Live, Load, Play, Property, Query, Show,
    ToService, ToWindow, Transport, Update, send,
};
use serde_json::Value;

/// Generous, for a loaded machine.
const TIMEOUT: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_millis(20);
/// Well below the 15 s a klangd waits for one that is ending.
const AT_ONCE: Duration = Duration::from_secs(8);
/// `KLANG_LINGER_S`: ends with its window; far longer than a test; short enough to wait out.
const WITH_WINDOW: &str = "0";
const STAYS: &str = "600";
const SHORT: &str = "2";
const SHORT_WAIT: Duration = Duration::from_secs(2);
/// Past the short linger: a klangd that had ended by it would be gone.
const PAST_SHORT: Duration = Duration::from_secs(5);

/// The folder of one test; its klangds end before it is removed.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        // Short: a socket's path has at most 107 bytes.
        let dir = std::env::temp_dir().join(format!("kd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("r")).unwrap();
        Folder(dir)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("r/k.sock")
    }

    /// The one way a klangd is started here: nothing of the person's is within its reach.
    fn klangd(&self, linger: &str) -> Klangd {
        self.klangd_at(Path::new(env!("CARGO_BIN_EXE_klangd")), linger)
    }

    /// A copy of klangd at `name` in this folder. `cp` writes it in a process of its own:
    /// Linux runs no file some process still holds open for writing.
    fn copy(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        let copied = Command::new("cp")
            .arg(env!("CARGO_BIN_EXE_klangd"))
            .arg(&path)
            .status();
        assert!(copied.unwrap().success());
        path
    }

    /// As a new build does it: another file takes the program's place.
    fn replace(&self, program: &Path) {
        std::fs::rename(self.copy("klangd.new"), program).unwrap();
    }

    fn klangd_at(&self, program: &Path, linger: &str) -> Klangd {
        let mut command = Command::new(program);
        command
            .arg("--demo")
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("f"))
            .env("XDG_CACHE_HOME", self.0.join("c"))
            .env("XDG_DATA_HOME", self.0.join("d"))
            .env("XDG_RUNTIME_DIR", self.0.join("r"))
            .env("TMPDIR", &self.0)
            .env("KLANG_SOCKET", self.socket())
            .env("KLANG_DEVICE", "alsa:null")
            .env("KLANG_LINGER_S", linger)
            .env("DBUS_SESSION_BUS_ADDRESS", "")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // Where cargo put Steam Audio's library.
        if let Some(path) = std::env::var_os("LD_LIBRARY_PATH") {
            command.env("LD_LIBRARY_PATH", path);
        }
        Klangd(command.spawn().unwrap())
    }

    /// A window on the socket, once somebody listens.
    fn window(&self) -> Window {
        let start = Instant::now();
        loop {
            match UnixStream::connect(self.socket()) {
                Ok(to) => return Window::over(to),
                Err(why) if start.elapsed() > TIMEOUT => panic!("nobody listens: {why}"),
                Err(_) => std::thread::sleep(RETRY),
            }
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A klangd of this test, killed should the test leave it running.
struct Klangd(Child);

impl Klangd {
    fn ended(&mut self) -> Option<ExitStatus> {
        self.0.try_wait().unwrap()
    }

    fn end(&mut self) -> ExitStatus {
        let start = Instant::now();
        while start.elapsed() < TIMEOUT {
            if let Some(status) = self.ended() {
                return status;
            }
            std::thread::sleep(RETRY);
        }
        panic!("klangd does not end");
    }
}

impl Drop for Klangd {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Window {
    to: UnixStream,
    from: Lines<UnixStream>,
}

impl Window {
    fn over(to: UnixStream) -> Window {
        to.set_read_timeout(Some(TIMEOUT)).unwrap();
        let from = Lines::new(to.try_clone().unwrap());
        Window { to, from }
    }

    /// None at the end of the stream.
    fn read(&mut self) -> Option<ToWindow> {
        self.from.read().unwrap()
    }

    fn welcomed(&mut self) {
        assert_eq!(self.read(), Some(ToWindow::Welcome));
    }

    /// Reads on until asked to come to the front.
    fn asked_to_raise(&mut self) {
        let raise = ToWindow::Update(Update::Raise {
            token: None,
            show: Show::Window,
        });
        while self.read().expect("the stream ended") != raise {}
    }

    /// As the open window does it: asked to come to the front, it says that it has.
    fn raised(&mut self) {
        self.asked_to_raise();
        send(&mut self.to, &ToService::Raised).unwrap();
    }

    fn send(&mut self, command: Ask) {
        send(&mut self.to, &ToService::Do(command)).unwrap();
    }

    /// Reads on to the first value of `property` that is `wanted`.
    fn told(&mut self, property: Property, wanted: impl Fn(&Value) -> bool) -> Value {
        loop {
            let ToWindow::Update(update) = self.read().expect("the stream ended") else {
                continue;
            };
            let Update::Set { property: p, value } = update else {
                continue;
            };
            let value = serde_json::from_str(value.text()).unwrap();
            if p == property && wanted(&value) {
                return value;
            }
        }
    }

    /// Puts on a song of the demo library and waits until it is heard.
    fn play(&mut self) {
        self.send(Ask::Start);
        let query = Query::Load(Load::BySound(BySound::Catalog { count: 1 }));
        send(&mut self.to, &ToService::Ask { id: 2, query }).unwrap();
        let catalog = self.told(Property::Library(Found::Catalog), |_| true);
        let id = catalog[0]["id"].as_str().unwrap().to_string();
        self.send(Ask::Play(Play::List {
            ids: vec![id],
            fade: 0.0,
            after: After::Stop,
        }));
        self.told(Property::Player(Live::Status), |status| {
            !status["song"].is_null() && status["paused"] == false
        });
    }

    /// Fails unless klangd still answers this window.
    fn served(&mut self) {
        let query = Query::Settings;
        send(&mut self.to, &ToService::Ask { id: 1, query }).unwrap();
        while !matches!(
            self.read().expect("the stream ended"),
            ToWindow::Reply { .. }
        ) {}
    }
}

#[test]
fn a_second_klangd_gives_up_and_the_first_serves_on() {
    let folder = Folder::new("one");
    let _first = folder.klangd(STAYS);
    let mut window = folder.window();
    window.welcomed();

    let start = Instant::now();
    let mut second = folder.klangd(STAYS);
    assert!(second.end().success(), "the second failed");
    // At once: not after it has waited for the lock.
    assert!(start.elapsed() < AT_ONCE, "it waited for the lock");
    window.served();
    assert!(folder.socket().exists());
}

#[test]
fn the_socket_of_a_killed_klangd_is_replaced() {
    let folder = Folder::new("stale");
    let mut killed = folder.klangd(STAYS);
    // Kept: its end would let klangd tidy up.
    let mut window = folder.window();
    window.welcomed();
    // SIGKILL: nothing is tidied up.
    let _ = killed.0.kill();
    killed.end();
    assert!(folder.socket().exists(), "nothing stale to replace");

    let _next = folder.klangd(STAYS);
    folder.window().welcomed();
}

#[test]
fn sigterm_ends_it_in_order() {
    let folder = Folder::new("term");
    let mut klangd = folder.klangd(STAYS);
    let mut window = folder.window();
    window.welcomed();
    window.served();

    let pid = klangd.0.id().to_string();
    let kill = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(kill.success());

    assert_eq!(klangd.end().code(), Some(0));
    assert!(!folder.socket().exists(), "the socket is left");
    while window.read().is_some() {}
}

#[test]
fn without_a_linger_it_ends_with_its_window() {
    let folder = Folder::new("gone");
    let mut klangd = folder.klangd(WITH_WINDOW);
    let mut window = folder.window();
    window.welcomed();
    drop(window);

    assert_eq!(klangd.end().code(), Some(0));
    assert!(!folder.socket().exists(), "the socket is left");
}

#[test]
fn it_stays_when_its_window_leaves() {
    let folder = Folder::new("stays");
    let mut klangd = folder.klangd(STAYS);
    let mut first = folder.window();
    first.welcomed();
    drop(first);
    std::thread::sleep(PAST_SHORT);
    assert!(klangd.ended().is_none(), "it ended with its window");

    let mut second = folder.window();
    second.welcomed();
    second.served();
}

#[test]
fn it_ends_once_it_was_silent_without_a_window() {
    let folder = Folder::new("linger");
    let mut klangd = folder.klangd(SHORT);
    let mut window = folder.window();
    window.welcomed();
    window.served();

    let left = Instant::now();
    drop(window);
    assert_eq!(klangd.end().code(), Some(0));
    assert!(left.elapsed() >= SHORT_WAIT, "after {:?}", left.elapsed());
    assert!(!folder.socket().exists(), "the socket is left");
}

#[test]
fn an_open_window_keeps_it_though_it_is_silent() {
    let folder = Folder::new("open");
    let mut klangd = folder.klangd(SHORT);
    let mut window = folder.window();
    window.welcomed();
    std::thread::sleep(PAST_SHORT);

    window.served();
    assert!(klangd.ended().is_none(), "it ended with a window open");
}

#[test]
fn a_song_that_is_heard_keeps_it_without_a_window() {
    let folder = Folder::new("plays");
    let mut klangd = folder.klangd(SHORT);
    let mut window = folder.window();
    window.welcomed();
    window.play();
    drop(window);
    std::thread::sleep(PAST_SHORT);
    assert!(klangd.ended().is_none(), "it ended while a song played");

    // Silent again: the clock runs from here.
    let mut window = folder.window();
    window.welcomed();
    window.send(Ask::Transport(Transport::Stop));
    window.served();
    drop(window);
    assert_eq!(klangd.end().code(), Some(0));
}

#[test]
fn a_second_window_is_taken_and_raises_the_first() {
    let folder = Folder::new("taken");
    let _klangd = folder.klangd(STAYS);
    let mut first = folder.window();
    first.welcomed();
    first.served();

    let mut second = folder.window();
    first.raised();
    assert_eq!(second.read(), Some(ToWindow::Taken));
    assert_eq!(second.read(), None);
    first.served();
}

#[test]
fn a_quit_ends_it_once_the_window_is_gone() {
    let folder = Folder::new("quit");
    let mut klangd = folder.klangd(STAYS);
    let mut window = folder.window();
    window.welcomed();
    window.send(Ask::Quit);
    while window.read().expect("the stream ended") != ToWindow::Update(Update::Quit) {}

    // Come while the first closes: not told "taken", its stream ends and it starts anew.
    let mut second = folder.window();
    std::thread::sleep(SHORT_WAIT);
    assert!(klangd.ended().is_none(), "the window is still open");
    drop(window);

    assert_eq!(second.read(), None);
    assert_eq!(klangd.end().code(), Some(0));
    assert!(!folder.socket().exists(), "the socket is left");
}

/// The window does not wait for an answer: it quits and closes its stream.
#[test]
fn a_quit_sent_at_the_very_end_still_counts() {
    let folder = Folder::new("quit-last");
    let mut klangd = folder.klangd(STAYS);
    let mut window = folder.window();
    window.welcomed();
    window.send(Ask::Quit);
    drop(window);

    assert_eq!(klangd.end().code(), Some(0));
}

#[test]
fn a_window_that_quits_and_stays_is_not_waited_for_ever() {
    let folder = Folder::new("quit-hangs");
    let mut klangd = folder.klangd(STAYS);
    let mut window = folder.window();
    window.welcomed();
    window.send(Ask::Quit);

    assert_eq!(klangd.end().code(), Some(0));
    while window.read().is_some() {}
}

/// Closed and started again at once: the first window is off the screen, its stream still
/// open. The second takes its place, also where klangd would end with its window.
#[test]
fn a_window_that_comes_while_the_first_closes_takes_its_place() {
    let folder = Folder::new("again");
    let mut klangd = folder.klangd(WITH_WINDOW);
    let mut first = folder.window();
    first.welcomed();
    let mut second = folder.window();
    // Closing, it does not come to the front, and says nothing.
    first.asked_to_raise();
    drop(first);

    second.welcomed();
    second.served();
    assert!(klangd.ended().is_none());
}

/// A first window that hangs: the second must not wait for ever.
#[test]
fn a_window_that_does_not_answer_counts_as_open() {
    let folder = Folder::new("hangs");
    let _klangd = folder.klangd(STAYS);
    let mut first = folder.window();
    first.welcomed();
    assert_eq!(folder.window().read(), Some(ToWindow::Taken));
}

#[test]
fn of_two_started_at_once_one_serves_both_windows() {
    let folder = Folder::new("both");
    let mut klangds = [folder.klangd(STAYS), folder.klangd(STAYS)];
    let mut first = folder.window();
    first.welcomed();
    let mut second = folder.window();
    first.raised();
    assert_eq!(second.read(), Some(ToWindow::Taken));

    let start = Instant::now();
    let given_up = loop {
        if let Some(status) = klangds.iter_mut().find_map(Klangd::ended) {
            break status;
        }
        assert!(start.elapsed() < TIMEOUT, "both stay");
        std::thread::sleep(RETRY);
    };
    assert!(given_up.success(), "{given_up}");
    first.served();
}

#[test]
fn the_socket_is_the_users_alone() {
    let folder = Folder::new("mode");
    let _klangd = folder.klangd(STAYS);
    let mut window = folder.window();
    window.welcomed();
    let mode = std::fs::metadata(folder.socket())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// A window that comes to a klangd whose program file was replaced gets no welcome: it
/// starts the new one.
#[test]
fn a_new_build_ends_it_when_a_window_comes() {
    let folder = Folder::new("new");
    let program = folder.copy("klangd");
    let mut klangd = folder.klangd_at(&program, STAYS);
    let mut first = folder.window();
    first.welcomed();
    first.served();
    drop(first);

    folder.replace(&program);
    assert_eq!(folder.window().read(), None, "the old one welcomed it");
    assert_eq!(klangd.end().code(), Some(0));
    assert!(!folder.socket().exists(), "the socket is left");

    let _next = folder.klangd_at(&program, STAYS);
    folder.window().welcomed();
}

#[test]
fn a_replaced_klangd_leaves_a_note_for_the_next() {
    let folder = Folder::new("note");
    let program = folder.copy("klangd");
    let mut klangd = folder.klangd_at(&program, STAYS);
    let mut window = folder.window();
    window.welcomed();
    window.play();
    drop(window);

    folder.replace(&program);
    assert_eq!(folder.window().read(), None);
    assert_eq!(klangd.end().code(), Some(0));
    let note = folder.0.join("r/k.sock.next");
    let found = std::fs::metadata(&note).expect("no note");
    assert_eq!(found.permissions().mode() & 0o777, 0o600);
    let text = std::fs::read_to_string(&note).unwrap();
    assert!(text.contains("playing: true"), "{text}");

    let _next = folder.klangd_at(&program, STAYS);
    folder.window().welcomed();
    assert!(!note.exists(), "the note is left");
}

#[test]
fn an_untouched_program_serves_the_next_window() {
    let folder = Folder::new("same");
    let program = folder.copy("klangd");
    let mut klangd = folder.klangd_at(&program, STAYS);
    let mut first = folder.window();
    first.welcomed();
    drop(first);

    let mut second = folder.window();
    second.welcomed();
    second.served();
    assert!(klangd.ended().is_none());
}

/// With a window open nothing is replaced.
#[test]
fn a_new_build_waits_while_a_window_is_open() {
    let folder = Folder::new("held");
    let program = folder.copy("klangd");
    let mut klangd = folder.klangd_at(&program, STAYS);
    let mut first = folder.window();
    first.welcomed();
    first.served();

    folder.replace(&program);
    let mut second = folder.window();
    first.raised();
    assert_eq!(second.read(), Some(ToWindow::Taken));
    first.served();
    assert!(klangd.ended().is_none());
}
