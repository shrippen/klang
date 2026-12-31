//! Internet radio through the real player, on the silent device, from a station of its own
//! on this machine: play, title, a dropped connection, pause, play again, stop.
#![cfg(feature = "demo")]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use klang_player::{
    AirState, Change, Event, InternetRadio, Library, OnAir, Origin, Player, RadioStation,
    RadioWire, Settings, SettingsCell, Status,
};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(30);
const SECRET: &str = "s3cret";
const RATE: u32 = 22_050;
/// Bytes between two titles.
const METAINT: usize = 8192;
/// Sent every [`STEP`]: a little faster than it plays.
const CHUNK: usize = 4096;
const STEP: Duration = Duration::from_millis(80);

/// Everything logged the way klang's programs hear it.
static LOGGED: Mutex<String> = Mutex::new(String::new());

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, about: &log::Metadata) -> bool {
        about.level() <= log::Level::Info || about.target().starts_with("klang")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let line = format!("{} {}\n", record.target(), record.args());
            LOGGED.lock().unwrap().push_str(&line);
        }
    }

    fn flush(&self) {}
}

/// A station: connection `n` says title `n`.
#[derive(Default)]
struct Station {
    connections: AtomicUsize,
    open: AtomicUsize,
    /// The connection that is cut off.
    cut: AtomicUsize,
}

impl Station {
    fn start() -> (Arc<Station>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let station = Arc::new(Station::default());
        let ours = station.clone();
        std::thread::spawn(move || {
            for asked in listener.incoming().flatten() {
                let station = ours.clone();
                std::thread::spawn(move || station.serve(asked));
            }
        });
        (station, format!("http://{address}/live?key={SECRET}"))
    }

    fn serve(&self, mut socket: TcpStream) {
        let mut lines = BufReader::new(socket.try_clone().unwrap()).lines();
        while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
        let number = self.connections.fetch_add(1, Ordering::SeqCst) + 1;
        self.open.fetch_add(1, Ordering::SeqCst);
        let _ = self.send(&mut socket, number);
        self.open.fetch_sub(1, Ordering::SeqCst);
    }

    fn send(&self, socket: &mut TcpStream, number: usize) -> std::io::Result<()> {
        write!(
            socket,
            "HTTP/1.1 200 OK\r\ncontent-type: audio/wav\r\nicy-metaint: {METAINT}\r\n\
             connection: close\r\n\r\n"
        )?;
        let title = format!("StreamTitle='Vane - Road {number}';");
        let mut block = title.into_bytes();
        block.resize(block.len().div_ceil(16) * 16, 0);

        let mut audio = wav_header();
        let mut until_title = METAINT;
        while self.cut.load(Ordering::SeqCst) != number {
            audio.resize(audio.len() + CHUNK, 0);
            for mut part in [std::mem::take(&mut audio)] {
                while part.len() >= until_title {
                    let rest = part.split_off(until_title);
                    socket.write_all(&part)?;
                    socket.write_all(&[(block.len() / 16) as u8])?;
                    socket.write_all(&block)?;
                    part = rest;
                    until_title = METAINT;
                }
                until_title -= part.len();
                socket.write_all(&part)?;
            }
            std::thread::sleep(STEP);
        }
        Ok(())
    }
}

/// Mono, 16 bit, without an end.
fn wav_header() -> Vec<u8> {
    let mut header = b"RIFF\xff\xff\xff\xffWAVEfmt ".to_vec();
    header.extend(16u32.to_le_bytes());
    header.extend(1u16.to_le_bytes());
    header.extend(1u16.to_le_bytes());
    header.extend(RATE.to_le_bytes());
    header.extend((RATE * 2).to_le_bytes());
    header.extend(2u16.to_le_bytes());
    header.extend(16u16.to_le_bytes());
    header.extend(b"data\xff\xff\xff\xff");
    header
}

fn player(dir: &Path) -> Player {
    let silent = klang_player::devices().iter().any(|d| d.id == SILENT);
    assert!(silent, "no {SILENT} device: the test would be heard");
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    let library = Library::demo(Path::new(WORLD), dir).unwrap();
    let cell = SettingsCell::new(settings);
    Player::with_library(cell, library, dir.to_path_buf()).unwrap()
}

fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < PATIENCE, "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn shows(player: &Player, done: impl Fn(&Status, &OnAir) -> bool) -> bool {
    let status = player.status();
    status.on_air.as_ref().is_some_and(|on| done(&status, on))
}

/// Seconds behind the live sound, held on tape.
fn behind(on: &OnAir) -> f64 {
    on.tape.as_ref().map_or(0.0, |tape| tape.behind_s)
}

fn heard(player: &Player, title: &str) {
    until(title, || {
        shows(player, |status, on| {
            on.state == AirState::Playing && on.title == title && status.position_s > 0.3
        })
    });
}

fn radio(url: String) -> InternetRadio {
    InternetRadio {
        id: "own".into(),
        name: "Own".into(),
        stream_url: url,
        home_page: None,
        cover: None,
    }
}

#[test]
fn a_station_plays_reconnects_pauses_and_stops() {
    log::set_logger(&Capture).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let (station, url) = Station::start();
    let dir = tempfile::tempdir().unwrap();
    let player = player(dir.path());

    player.tune_live(radio(url));
    heard(&player, "Vane - Road 1");
    assert_eq!(player.status().length_s, None);
    until("the station's sound path", || {
        player.status().path.is_some_and(|path| {
            path.origin == Origin::Radio && !path.changes.contains(&Change::Transcoded)
        })
    });

    station.cut.store(1, Ordering::SeqCst);
    heard(&player, "Vane - Road 2");

    // Held on tape: the reception goes on through a pause.
    player.pause();
    until("paused and behind", || {
        shows(&player, |_, on| {
            on.state == AirState::Paused && behind(on) > 1.0
        })
    });
    assert_eq!(station.open.load(Ordering::SeqCst), 1);

    player.resume();
    heard(&player, "Vane - Road 2");
    assert_eq!(station.connections.load(Ordering::SeqCst), 2);

    player.stop();
    until("stopped", || player.status().on_air.is_none());
    until("disconnected", || station.open.load(Ordering::SeqCst) == 0);

    let told: Vec<String> = player
        .events()
        .try_iter()
        .filter_map(|event| match event {
            Event::Title { title, .. } => Some(title),
            Event::Trouble(why) => panic!("trouble: {why}"),
            _ => None,
        })
        .collect();
    assert_eq!(told, ["Vane - Road 1", "Vane - Road 2"]);
    let logged = LOGGED.lock().unwrap();
    assert!(!logged.contains(SECRET), "{logged}");
}

/// Zapping: no connection outlives its station, and quitting does not wait for one that hangs.
#[test]
fn zapping_leaves_one_connection_and_quitting_waits_for_none() {
    let (station, url) = Station::start();
    let dir = tempfile::tempdir().unwrap();
    let player = player(dir.path());
    for _ in 0..20 {
        player.tune_live(radio(url.clone()));
    }
    until("one connection left", || {
        shows(&player, |_, on| on.state == AirState::Playing)
            && station.open.load(Ordering::SeqCst) == 1
    });

    // A server that accepts and never answers.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let hangs = format!("http://{}/", silent.local_addr().unwrap());
    let began = Instant::now();
    for _ in 0..20 {
        player.tune_live(radio(hangs.clone()));
    }
    until("the last one asked", || {
        shows(&player, |_, on| on.state == AirState::Connecting)
    });
    drop(player);
    assert!(began.elapsed() < Duration::from_secs(3), "{began:?}");
}

/// The demo's station needs no network, and its title is a song of the demo's.
#[test]
fn a_demo_station_plays_and_names_a_song_of_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let player = player(dir.path());
    let stations = player.library().internet_radios().unwrap();

    player.tune_live(stations[0].clone());

    until("heard and found", || {
        shows(&player, |status, on| {
            on.state == AirState::Playing && on.song.is_some() && status.position_s > 2.0
        })
    });
}

/// The whole way on the demo's station: heard, paused, on at the same place, back, live.
#[test]
fn a_demo_station_is_paused_wound_back_and_brought_live() {
    let dir = tempfile::tempdir().unwrap();
    let player = player(dir.path());
    let stations = player.library().internet_radios().unwrap();
    let held = || {
        let on = player.status().on_air?;
        Some(on.tape?.held_s)
    };
    let playing = |done: fn(f64, f64) -> bool| {
        shows(&player, move |status, on| {
            on.state == AirState::Playing && done(status.position_s, behind(on))
        })
    };

    player.tune_live(stations[0].clone());
    until("heard live", || {
        playing(|at, behind| at > 3.0 && behind == 0.0)
    });

    player.pause();
    until("paused", || {
        shows(&player, |_, on| {
            on.state == AirState::Paused && behind(on) > 2.0
        })
    });
    let left = player.status().position_s;
    player.resume();
    until("on again", || playing(|_, behind| behind > 2.0));
    until("from the same place", || player.status().position_s > left);
    assert!(player.status().position_s < left + 2.0, "a jump");

    player.seek(0.0);
    let back = held().unwrap();
    until("from the start", || {
        shows(&player, |status, on| {
            on.state == AirState::Playing && status.position_s > 1.0 && behind(on) > back - 3.0
        })
    });

    player.seek(held().unwrap());
    until("live again", || {
        playing(|at, behind| at > 1.0 && behind == 0.0)
    });
    let marks = player.status().on_air.unwrap().tape.unwrap().marks;
    assert_eq!(marks.len(), 1, "{marks:?}");

    player.stop();
    until("stopped", || player.status().on_air.is_none());
}

/// Anyone can enter a station in the list, also one that leads home; the same address played
/// from the server's stations is the person's own.
#[test]
fn a_listed_station_does_not_lead_into_the_own_network() {
    let (home, url) = Station::start();
    let dir = tempfile::tempdir().unwrap();
    let player = player(dir.path());
    let listed = RadioStation {
        also: Vec::new(),
        id: "x".into(),
        name: "X".into(),
        url,
        wire: RadioWire::Plain,
        codec: "MP3".into(),
        bitrate: 128,
        tags: String::new(),
        country: String::new(),
        popularity: 0,
        place: 0,
    };

    player.tune_listed(&listed, "town/DE/Hamburg".into());
    until("given up", || {
        shows(&player, |_, on| on.state != AirState::Connecting)
    });

    assert!(shows(&player, |_, on| on.state == AirState::Failed));
    assert_eq!(home.connections.load(Ordering::SeqCst), 0, "asked");
}
