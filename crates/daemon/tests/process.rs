//! `klangd` as a program: the real binary, always the demo library, into the silent device,
//! on no bus, with every folder and the socket in a folder of the test.

#![cfg(feature = "demo")]

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use klang_wire::{Lines, Query, ToService, ToWindow, Update, send};

/// Generous, for a loaded machine.
const TIMEOUT: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_millis(20);
/// Well below the 15 s a klangd waits for one that is ending.
const AT_ONCE: Duration = Duration::from_secs(8);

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
    fn klangd(&self) -> Klangd {
        let mut command = Command::new(env!("CARGO_BIN_EXE_klangd"));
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
        while self.read().expect("the stream ended") != ToWindow::Update(Update::Raise) {}
    }

    /// As the open window does it: asked to come to the front, it says that it has.
    fn raised(&mut self) {
        self.asked_to_raise();
        send(&mut self.to, &ToService::Raised).unwrap();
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
    let _first = folder.klangd();
    let mut window = folder.window();
    window.welcomed();

    let start = Instant::now();
    let mut second = folder.klangd();
    assert!(second.end().success(), "the second failed");
    // At once: the window that started it waits for its end when it closes.
    assert!(start.elapsed() < AT_ONCE, "it waited for the lock");
    window.served();
    assert!(folder.socket().exists());
}

#[test]
fn the_socket_of_a_killed_klangd_is_replaced() {
    let folder = Folder::new("stale");
    let mut killed = folder.klangd();
    // Kept: its end would let klangd tidy up.
    let mut window = folder.window();
    window.welcomed();
    // SIGKILL: nothing is tidied up.
    let _ = killed.0.kill();
    killed.end();
    assert!(folder.socket().exists(), "nothing stale to replace");

    let _next = folder.klangd();
    folder.window().welcomed();
}

#[test]
fn sigterm_ends_it_in_order() {
    let folder = Folder::new("term");
    let mut klangd = folder.klangd();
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
fn it_ends_when_its_window_is_gone() {
    let folder = Folder::new("gone");
    let mut klangd = folder.klangd();
    let mut window = folder.window();
    window.welcomed();
    drop(window);

    assert_eq!(klangd.end().code(), Some(0));
    assert!(!folder.socket().exists(), "the socket is left");
}

#[test]
fn a_second_window_is_taken_and_raises_the_first() {
    let folder = Folder::new("taken");
    let _klangd = folder.klangd();
    let mut first = folder.window();
    first.welcomed();
    first.served();

    let mut second = folder.window();
    first.raised();
    assert_eq!(second.read(), Some(ToWindow::Taken));
    assert_eq!(second.read(), None);
    first.served();
}

/// Closed and started again at once: the first window is off the screen, its stream still
/// open. Told "taken", the second would end too, and no klang is left.
#[test]
fn a_window_that_comes_while_the_first_closes_is_not_turned_away() {
    let folder = Folder::new("again");
    let mut klangd = folder.klangd();
    let mut first = folder.window();
    first.welcomed();
    let mut second = folder.window();
    // Closing, it does not come to the front, and says nothing.
    first.asked_to_raise();
    drop(first);

    assert_eq!(second.read(), None, "turned away");
    assert_eq!(klangd.end().code(), Some(0));
    let _next = folder.klangd();
    folder.window().welcomed();
}

/// A first window that hangs: the second must not wait for ever.
#[test]
fn a_window_that_does_not_answer_counts_as_open() {
    let folder = Folder::new("hangs");
    let _klangd = folder.klangd();
    let mut first = folder.window();
    first.welcomed();
    assert_eq!(folder.window().read(), Some(ToWindow::Taken));
}

#[test]
fn of_two_started_at_once_one_serves_both_windows() {
    let folder = Folder::new("both");
    let mut klangds = [folder.klangd(), folder.klangd()];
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
    let _klangd = folder.klangd();
    let mut window = folder.window();
    window.welcomed();
    let mode = std::fs::metadata(folder.socket())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}
