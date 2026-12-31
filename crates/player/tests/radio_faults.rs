//! Stations that break off, fall silent or send no audio, through the real player on the
//! silent device: reader, engine and core must never wait for each other.
#![cfg(feature = "demo")]

use std::io::{BufRead, BufReader, Result, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use klang_player::{AirState, InternetRadio, Library, OnAir, Player, Settings, SettingsCell};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(45);
const WAV: &str = "audio/wav";
const STEP: Duration = Duration::from_millis(100);
/// 44 kB/s: 16 bit mono.
const FAST_HZ: u32 = 22_050;
/// 64 kbit/s.
const SLOW_HZ: u32 = 4_000;
/// What a slow station sends at once: enough for a decoder to open.
const BURST_S: u32 = 6;

/// What a test tells its station.
#[derive(Default)]
struct Wishes {
    /// Connections asked for.
    asked: AtomicUsize,
    /// The first connection is to end.
    cut: AtomicBool,
}

/// A station that does with connection `n` what `script` says.
fn station(
    script: impl Fn(usize, &mut TcpStream, &Wishes) -> Result<()> + Send + Sync + 'static,
) -> (Arc<Wishes>, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let wishes = Arc::new(Wishes::default());
    let (ours, script) = (wishes.clone(), Arc::new(script));
    std::thread::spawn(move || {
        for mut socket in listener.incoming().flatten() {
            let (wishes, script) = (ours.clone(), script.clone());
            std::thread::spawn(move || {
                let mut lines = BufReader::new(socket.try_clone().unwrap()).lines();
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let number = wishes.asked.fetch_add(1, Ordering::SeqCst) + 1;
                let _ = script(number, &mut socket, &wishes);
            });
        }
    });
    (wishes, format!("http://{address}/live"))
}

fn answer(socket: &mut TcpStream, content_type: &str) -> Result<()> {
    write!(
        socket,
        "HTTP/1.1 200 OK\r\ncontent-type: {content_type}\r\nconnection: close\r\n\r\n"
    )
}

fn refuse(socket: &mut TcpStream) -> Result<()> {
    write!(socket, "HTTP/1.1 404 Gone\r\nconnection: close\r\n\r\n")
}

/// Mono, 16 bit, without an end.
fn wav_header(rate: u32) -> Vec<u8> {
    let mut header = b"RIFF\xff\xff\xff\xffWAVEfmt ".to_vec();
    header.extend(16u32.to_le_bytes());
    header.extend(1u16.to_le_bytes());
    header.extend(1u16.to_le_bytes());
    header.extend(rate.to_le_bytes());
    header.extend((rate * 2).to_le_bytes());
    header.extend(2u16.to_le_bytes());
    header.extend(16u16.to_le_bytes());
    header.extend(b"data\xff\xff\xff\xff");
    header
}

/// So many seconds of silence at once.
fn at_once(socket: &mut TcpStream, rate: u32, seconds: u32) -> Result<()> {
    socket.write_all(&vec![0; (rate * 2 * seconds) as usize])
}

/// Silence as it plays, until `done`.
fn in_time(socket: &mut TcpStream, rate: u32, done: impl Fn(Duration) -> bool) -> Result<()> {
    let chunk = vec![0; (rate * 2 / 10) as usize];
    let began = Instant::now();
    while !done(began.elapsed()) {
        socket.write_all(&chunk)?;
        std::thread::sleep(STEP);
    }
    Ok(())
}

fn tuned(dir: &Path, url: String) -> Player {
    let silent = klang_player::devices().iter().any(|d| d.id == SILENT);
    assert!(silent, "no {SILENT} device: the test would be heard");
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    let library = Library::demo(Path::new(WORLD), dir).unwrap();
    let cell = SettingsCell::new(settings);
    let player = Player::with_library(cell, library, dir.to_path_buf()).unwrap();
    player.tune_live(InternetRadio {
        id: "own".into(),
        name: "Own".into(),
        stream_url: url,
        home_page: None,
        cover: None,
    });
    player
}

fn until(player: &Player, what: &str, done: impl Fn(f64, &OnAir) -> bool) {
    let start = Instant::now();
    loop {
        let status = player.status();
        let on = status.on_air.as_ref();
        if on.is_some_and(|on| done(status.position_s, on)) {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "never: {what}; {on:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn held(on: &OnAir) -> f64 {
    on.tape.as_ref().map_or(0.0, |tape| tape.held_s)
}

fn behind(on: &OnAir) -> f64 {
    on.tape.as_ref().map_or(0.0, |tape| tape.behind_s)
}

/// The deck runs dry, gets too little to go on, and the connection breaks: the next one
/// must reach it.
#[test]
fn a_station_that_breaks_off_after_running_dry_is_heard_again() {
    let (_, url) = station(|number, socket, _| {
        answer(socket, WAV)?;
        socket.write_all(&wav_header(FAST_HZ))?;
        if number > 1 {
            return in_time(socket, FAST_HZ, |_| false);
        }
        in_time(socket, FAST_HZ, |sent| sent > Duration::from_secs(5))?;
        std::thread::sleep(Duration::from_secs(6));
        socket.write_all(&vec![0; 70_000])
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);

    // The first connection holds less than 10 s.
    until(&player, "the second connection", |at, on| {
        on.state == AirState::Playing && at > 10.0
    });
}

#[test]
fn a_station_that_sends_no_audio_fails() {
    let (_, url) = station(|_, socket, _| {
        answer(socket, "audio/mpeg")?;
        let junk = b"no audio at all ".repeat(1024);
        loop {
            socket.write_all(&junk)?;
            std::thread::sleep(STEP);
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);

    until(&player, "failed", |_, on| on.state == AirState::Failed);
    assert!(!player.status().on_air.unwrap().why.is_empty());
}

/// Gone for good with little left on the tape: it plays out, then fails with the station's
/// reason.
#[test]
fn the_end_of_a_gone_stations_tape_is_reached_from_close_by() {
    let (wishes, url) = station(|number, socket, wishes| {
        if number > 1 {
            return refuse(socket);
        }
        answer(socket, WAV)?;
        socket.write_all(&wav_header(SLOW_HZ))?;
        at_once(socket, SLOW_HZ, BURST_S)?;
        in_time(socket, SLOW_HZ, |_| wishes.cut.load(Ordering::SeqCst))
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);
    until(&player, "held", |at, on| at > 1.0 && held(on) > 8.0);
    player.seek(0.0);
    until(&player, "behind", |_, on| behind(on) > 5.0);
    wishes.cut.store(true, Ordering::SeqCst);
    until(&player, "asked again", |_, _| {
        wishes.asked.load(Ordering::SeqCst) > 1
    });
    std::thread::sleep(Duration::from_millis(500));

    let held = held(&player.status().on_air.unwrap());
    player.seek(held - 3.0);

    until(&player, "failed", |_, on| {
        on.state == AirState::Failed && on.why.contains("404")
    });
}

/// The tape counts a silence inside a connection, the sound does not: its end is reached
/// all the same.
#[test]
fn the_end_of_a_tape_with_a_silence_is_reached() {
    let (_, url) = station(|number, socket, _| {
        if number > 1 {
            return refuse(socket);
        }
        answer(socket, WAV)?;
        socket.write_all(&wav_header(SLOW_HZ))?;
        at_once(socket, SLOW_HZ, BURST_S)?;
        in_time(socket, SLOW_HZ, |sent| sent > Duration::from_secs(7))?;
        std::thread::sleep(Duration::from_secs(14));
        at_once(socket, SLOW_HZ, 1)
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);
    until(&player, "held", |at, on| at > 1.0 && held(on) > 5.0);
    player.seek(0.0);

    until(&player, "failed", |_, on| {
        on.state == AirState::Failed && on.why.contains("404")
    });
}

/// 48 kbit/s: what is left of a few seconds is less than a decoder waits for.
const THIN_HZ: u32 = 3_000;

fn waits_with_a_reason(on: &OnAir) -> bool {
    on.state == AirState::Retrying && !on.why.is_empty()
}

#[test]
fn a_station_whose_first_connection_holds_no_audio_is_heard() {
    let (_, url) = station(|number, socket, _| {
        answer(socket, WAV)?;
        if number == 1 {
            return socket.write_all(&[0; 500]);
        }
        socket.write_all(&wav_header(FAST_HZ))?;
        in_time(socket, FAST_HZ, |_| false)
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);

    until(&player, "heard", |at, on| {
        on.state == AirState::Playing && at > 2.0
    });
}

/// A short pause, a long silence, then nothing answers: the reason is shown.
#[test]
fn a_station_lost_after_a_short_pause_says_why() {
    let (_, url) = station(|number, socket, _| {
        if number > 1 {
            return Ok(());
        }
        answer(socket, WAV)?;
        socket.write_all(&wav_header(SLOW_HZ))?;
        at_once(socket, SLOW_HZ, BURST_S)?;
        in_time(socket, SLOW_HZ, |sent| sent > Duration::from_secs(7))?;
        std::thread::sleep(Duration::from_secs(14));
        at_once(socket, SLOW_HZ, 1)
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);
    until(&player, "heard", |at, _| at > 1.0);

    player.pause();
    std::thread::sleep(Duration::from_millis(300));
    player.resume();

    until(&player, "retrying", |_, on| waits_with_a_reason(on));
}

/// Wound back to the last seconds of a lost connection: they play, then the reason shows.
#[test]
fn the_rest_of_a_lost_connection_is_played() {
    let (wishes, url) = station(|number, socket, wishes| {
        if number > 1 {
            return Ok(());
        }
        answer(socket, WAV)?;
        socket.write_all(&wav_header(THIN_HZ))?;
        at_once(socket, THIN_HZ, BURST_S)?;
        in_time(socket, THIN_HZ, |_| wishes.cut.load(Ordering::SeqCst))
    });
    let dir = tempfile::tempdir().unwrap();
    let player = tuned(dir.path(), url);
    until(&player, "held", |at, on| at > 1.0 && held(on) > 8.0);
    wishes.cut.store(true, Ordering::SeqCst);
    until(&player, "retrying", |_, on| waits_with_a_reason(on));

    let held = held(&player.status().on_air.unwrap());
    player.seek(held - 5.0);
    until(&player, "behind", |at, on| behind(on) > 3.0 && at < 3.0);

    until(&player, "the rest, then why", |at, on| {
        at > 3.0 && waits_with_a_reason(on)
    });
}
