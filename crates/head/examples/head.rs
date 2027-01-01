//! Switches the camera on and says how the head is turned, until Ctrl+C: what the camera
//! measures, beside what the music gets of it.
//! `cargo run --release -p klang-head --example head [camera]`
//!
//! With `--record FILE` it leads through about a minute of moves and writes what every look
//! gave as YAML, only numbers, then ends.
#![allow(clippy::print_stdout)]

use std::fs::{File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use klang_head::{Glance, Source, State, Tracker};

/// The moves of a recording: name in the file, seconds, what to do.
const MOVES: [(&str, u64, &str); 7] = [
    (
        "geradeaus",
        5,
        "Still geradeaus auf den Bildschirm schauen.",
    ),
    (
        "rechts",
        12,
        "Langsam nach RECHTS drehen, bis der Kopf verloren geht, und zurück.",
    ),
    (
        "links",
        12,
        "Langsam nach LINKS drehen, bis der Kopf verloren geht, und zurück.",
    ),
    (
        "schnell-rechts",
        8,
        "Dreimal schnell nach rechts und zurück.",
    ),
    ("hin-und-her", 6, "Schnell hin und her."),
    (
        "hand",
        6,
        "Geradeaus schauen, Hand vor das Gesicht, und wieder weg.",
    ),
    ("musik", 12, "Wie beim Musikhören: frei bewegen."),
];
/// Seconds before the first move, recorded too: the front is found in them.
const WARM_UP: (&str, u64, &str) = ("vorlauf", 3, "Gleich geht es los. Geradeaus schauen.");
/// The longest wait for the camera's next look.
const SILENT: Duration = Duration::from_secs(10);
/// Only the owner reads a recording.
const OWN: u32 = 0o600;

fn main() -> Result<(), String> {
    let mut camera = None;
    let mut record = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--record" {
            record = Some(arguments.next().ok_or("--record braucht eine Datei")?);
            continue;
        }
        camera = Some(argument);
    }

    let heard = Arc::new(Mutex::new([0.0f32; 3]));
    let told = heard.clone();
    let turned = move |head: klang_dsp::Head| {
        let angles = [head.yaw, head.pitch, head.roll].map(f32::to_degrees);
        *told.lock().unwrap_or_else(PoisonError::into_inner) = angles;
    };
    let tracker = Tracker::start(Source::Webcam, camera, None, turned);

    if let Some(path) = record {
        return write_moves(&tracker, &path);
    }
    watch(&tracker, &heard)
}

/// Says what is measured and heard, until Ctrl+C.
fn watch(tracker: &Tracker, heard: &Mutex<[f32; 3]>) -> ! {
    loop {
        std::thread::sleep(Duration::from_millis(200));
        print!("{:?}  ", tracker.cameras());
        let state = match tracker.state() {
            State::Seen(_) => "seen".into(),
            other => format!("{other:?}"),
        };
        let measured = tracker.measured().map_or("    --".into(), |head| {
            format!("{:6.1}", head.yaw.to_degrees())
        });
        let [yaw, pitch, roll] = *heard.lock().unwrap_or_else(PoisonError::into_inner);
        println!(
            "measured yaw {measured}  music: yaw {yaw:6.1}  pitch {pitch:6.1}  roll {roll:6.1}  {state}"
        );
    }
}

fn next(tracker: &Tracker, looks: &Receiver<Glance>) -> Result<Glance, String> {
    looks
        .recv_timeout(SILENT)
        .map_err(|_| format!("Die Kamera liefert nichts: {:?}", tracker.state()))
}

fn create(path: &str) -> io::Result<File> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(OWN)
        .open(path)?;
    // One that was there before keeps its mode otherwise.
    file.set_permissions(Permissions::from_mode(OWN))?;
    Ok(file)
}

/// Leads through the moves and writes every look of them.
fn write_moves(tracker: &Tracker, path: &str) -> Result<(), String> {
    let looks = tracker.looks();
    println!("Kamera geht an …");
    let first = next(tracker, &looks)?;
    let failed = |why: io::Error| format!("{path}: {why}");
    let mut file = create(path).map_err(failed)?;
    write!(file, "{}", first.format.yaml()).map_err(failed)?;

    let mut taken = Vec::new();
    for (name, seconds, what) in std::iter::once(WARM_UP).chain(MOVES) {
        println!("\n▶ {name} ({seconds} s): {what}");
        write!(file, "- name: {name}\n  looks:\n").map_err(failed)?;
        let until = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < until {
            let look = next(tracker, &looks)?;
            taken.push(look.taken);
            write!(file, "{}", look.yaml()).map_err(failed)?;
        }
    }

    let gaps: Vec<f64> = taken.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let whole: f64 = gaps.iter().sum();
    let longest = gaps.iter().copied().fold(0.0, f64::max);
    println!(
        "\nFertig: {path}\nBilder je Sekunde: im Mittel {:.1}, im schlechtesten Fall {:.1}.",
        gaps.len() as f64 / whole,
        1.0 / longest
    );
    Ok(())
}
