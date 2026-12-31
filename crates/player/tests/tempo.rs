//! The tempo button at the real player, on the silent device. It measures real time, so it
//! has a file of its own: cargo runs it beside no other test. Among the scenes a machine of
//! two cores never got to stretch at double speed.

#![cfg(feature = "demo")]

use std::path::Path;
use std::time::{Duration, Instant};

use klang_player::{Library, Pause, Player, Settings, SettingsCell, Silence, Start, Status, Tempo};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(60);
/// Seconds into a song that show it really plays.
const MOVED_S: f64 = 0.5;

fn until(player: &Player, what: &str, mut done: impl FnMut(&Status) -> bool) {
    let start = Instant::now();
    while !done(&player.status()) {
        assert!(start.elapsed() < PATIENCE, "never {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_faster_tempo_moves_the_song_on_faster() {
    let silent = klang_player::devices().iter().any(|d| d.id == SILENT);
    assert!(silent, "no {SILENT} device: the test would be heard");
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(Path::new(WORLD), dir.path()).unwrap();
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    settings.tempo_button = true;
    let cell = SettingsCell::new(settings);
    let player = Player::with_library(cell, library, dir.path().to_path_buf()).unwrap();

    let songs = player.library().random(2).unwrap();
    let first = songs[0].id.clone();
    player.play_list(songs, 0, Box::new(Silence), Start::Cut, Pause::Keep);
    until(&player, "began", |status| {
        status.song.as_ref().is_some_and(|song| song.id == first) && status.position_s > MOVED_S
    });
    player.set_tempo(Tempo::of(200));
    until(&player, "told the tempo", |status| {
        status.tempo == Some(Tempo::of(200))
    });

    // A busy machine renders late and then catches up: some second of the song's rest runs
    // at the tempo, none does at normal.
    let (mut from, mut since) = (player.status().position_s, Instant::now());
    until(&player, "at the tempo", |status| {
        let passed = since.elapsed().as_secs_f64();
        if passed < 1.0 {
            return false;
        }
        let pace = (status.position_s - from) / passed;
        (from, since) = (status.position_s, Instant::now());
        (1.5..2.3).contains(&pace)
    });
}
