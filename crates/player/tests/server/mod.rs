//! What the tests against the Navidrome of `tools/navidrome.sh` share: its sign-in, a line
//! to it that can be cut, and a player with folders of its own.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use klang_navidrome::{Client, Config, SignInFor};
use klang_player::{Guests, Muse, Player, Settings, SettingsCell, Silence, Song, Status};

const URL_VAR: &str = "KLANG_TEST_NAVIDROME_URL";
const USER_VAR: &str = "KLANG_TEST_NAVIDROME_USER";
const PASSWORD_VAR: &str = "KLANG_TEST_NAVIDROME_PASSWORD";

/// The longest song here is 30 s, twice over under repeat.
pub const PATIENCE: Duration = Duration::from_secs(90);
pub const STEP: Duration = Duration::from_millis(100);
const SCROBBLE: &str = "/rest/scrobble";
const REPORT: &str = "/rest/reportPlayback";

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: tools/navidrome.sh test"))
}

pub fn url() -> String {
    var(URL_VAR)
}

/// Settings for the server at `url`, the sign-in over http said yes to. The password stays
/// in memory: no key store. Silent.
pub fn settings(url: &str) -> Settings {
    let mut settings = Settings::default();
    settings.navidrome.url = url.to_string();
    settings.navidrome.user = var(USER_VAR);
    settings.navidrome.password = var(PASSWORD_VAR);
    settings.navidrome.plain_login_plays = url.to_string();
    settings.output.device = Some("alsa:null".to_string());

    settings
}

/// A client straight to the server, past any player.
pub fn client() -> Client {
    let client = Client::new(&Config {
        url: url(),
        user: var(USER_VAR),
        password: var(PASSWORD_VAR),
    })
    .unwrap();
    client.allow_plain_login(&url(), SignInFor::Plays);

    client
}

pub fn now_s() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since.as_secs() as i64
}

/// The line between player and server.
#[derive(Default)]
pub struct Line {
    cut: AtomicBool,
    /// Scrobbles reach the server, their answers not the player.
    deaf: AtomicBool,
    open: Mutex<Vec<TcpStream>>,
    pub scrobbles: AtomicUsize,
    pub reports: AtomicUsize,
}

pub struct Relay {
    pub url: String,
    pub line: Arc<Line>,
}

impl Relay {
    pub fn new() -> Relay {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let server = url().trim_start_matches("http://").to_string();
        let line: Arc<Line> = Arc::default();
        let of_thread = line.clone();
        std::thread::spawn(move || {
            for from in listener.incoming().flatten() {
                join(&of_thread, from, &server);
            }
        });

        Relay { url: address, line }
    }

    pub fn cut(&self) {
        self.line.cut.store(true, Ordering::SeqCst);
        for socket in self.line.open.lock().unwrap().drain(..) {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }

    #[allow(dead_code)] // Not used by every test binary.
    pub fn lose_answers(&self) {
        self.line.deaf.store(true, Ordering::SeqCst);
    }

    pub fn mend(&self) {
        self.line.deaf.store(false, Ordering::SeqCst);
        self.line.cut.store(false, Ordering::SeqCst);
    }
}

fn join(line: &Arc<Line>, from: TcpStream, server: &str) {
    if line.cut.load(Ordering::SeqCst) {
        return;
    }
    let to = TcpStream::connect(server).unwrap();
    let mut open = line.open.lock().unwrap();
    open.push(from.try_clone().unwrap());
    open.push(to.try_clone().unwrap());
    // Set once this connection asked to count a play.
    let scrobbled: Arc<AtomicBool> = Arc::default();
    pipe(
        line.clone(),
        from.try_clone().unwrap(),
        to.try_clone().unwrap(),
        Watch::Asks,
        scrobbled.clone(),
    );
    pipe(line.clone(), to, from, Watch::Answers, scrobbled);
}

#[derive(Clone, Copy, PartialEq)]
enum Watch {
    Asks,
    Answers,
}

fn pipe(
    line: Arc<Line>,
    mut from: TcpStream,
    mut to: TcpStream,
    watch: Watch,
    scrobbled: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut chunk = [0; 16 * 1024];
        while let Ok(n @ 1..) = from.read(&mut chunk) {
            if watch == Watch::Asks {
                // Counted only: an ask carries the sign-in and is never printed.
                let text = String::from_utf8_lossy(&chunk[..n]);
                line.reports
                    .fetch_add(text.matches(REPORT).count(), Ordering::SeqCst);
                let scrobbles = text.matches(SCROBBLE).count();
                line.scrobbles.fetch_add(scrobbles, Ordering::SeqCst);
                if scrobbles > 0 {
                    scrobbled.store(true, Ordering::SeqCst);
                }
            }
            let lost = watch == Watch::Answers
                && line.deaf.load(Ordering::SeqCst)
                && scrobbled.load(Ordering::SeqCst);
            if lost {
                let _ = from.shutdown(Shutdown::Both);
                break;
            }
            if to.write_all(&chunk[..n]).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Write);
    });
}

/// A player with folders of its own, behind a relay.
pub struct Desk {
    pub player: Player,
    pub relay: Relay,
    pub server: Client,
    #[allow(dead_code)] // Not read by every test binary.
    pub began: i64,
    dir: tempfile::TempDir,
}

impl Desk {
    pub fn new() -> Desk {
        Desk::in_dir(tempfile::tempdir().unwrap(), Relay::new(), now_s())
    }

    /// klang closed and opened again on the same folders, the line mended first.
    #[allow(dead_code)] // Not used by every test binary.
    pub fn again(self) -> Desk {
        let Desk {
            player,
            relay,
            dir,
            began,
            ..
        } = self;
        drop(player);
        relay.mend();

        Desk::in_dir(dir, relay, began)
    }

    fn in_dir(dir: tempfile::TempDir, relay: Relay, began: i64) -> Desk {
        let settings = SettingsCell::new(settings(&relay.url));
        let history = dir.path().join("history.yaml");
        let cache = dir.path().join("cache");
        let player = Player::open_in(settings, Muse::Skip, cache, history).unwrap();

        Desk {
            player,
            relay,
            server: client(),
            began,
            dir,
        }
    }

    pub fn song(&self, title: &str) -> Song {
        let found = self.server.search(title, 10).unwrap().songs;
        found
            .into_iter()
            .find(|song| song.title == title)
            .unwrap_or_else(|| panic!("no song {title}"))
    }

    /// The songs as the queue, nothing after them.
    pub fn put_on(&self, songs: &[&Song]) {
        let songs = songs.iter().map(|song| (*song).clone()).collect();
        self.player
            .put_on(songs, 0, Box::new(Silence), Guests::Never);
    }

    pub fn until(&self, what: &str, is: impl Fn(&Status) -> bool) -> Status {
        let end = Instant::now() + PATIENCE;
        loop {
            let status = self.player.status();
            if is(&status) {
                return status;
            }
            assert!(
                Instant::now() < end,
                "never: {what}; {:?} at {}, paused {}",
                status.song.as_ref().map(|song| &song.title),
                status.position_s,
                status.paused
            );
            sleep(STEP);
        }
    }

    /// Waits until `song` is past second `at`.
    pub fn hears(&self, song: &Song, at: f64) {
        self.until(&format!("{} at {at}", song.title), |status| {
            status.song.as_ref().is_some_and(|s| s.id == song.id) && status.position_s >= at
        });
    }
}
