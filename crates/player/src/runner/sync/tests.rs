use std::time::Instant;

use klang_navidrome::Song;

use super::*;
use crate::core::{Core, Pause, Piece, Tuning};
use crate::{Dj, Loudness, Start};

fn song(id: &str) -> Song {
    Song {
        id: id.into(),
        duration_s: 200,
        ..Song::default()
    }
}

/// A core whose first song plays, and a sync that began with it.
fn playing() -> (tempfile::TempDir, Core, Sync) {
    let mut core = Core::new(Tuning {
        loudness: Loudness::Off,
        crossfade_s: 0.0,
        ambience: true,
        dj: Dj::Off,
        dj_mode: Default::default(),
        tempo_button: false,
        skip: None,
    });
    let songs = vec![song("a"), song("b")];
    core.step(
        Input::List {
            songs,
            at: 0,
            how: Start::Cut,
            pause: Pause::End,
        },
        Instant::now(),
    );
    core.step(
        Input::Local {
            piece: Piece::Song(song("a")),
            path: "a.flac".into(),
            growing: None,
        },
        Instant::now(),
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("queue.yaml");
    let sync = Sync::open(&file, core.queue(), &core.kept(), "here".to_string());

    (dir, core, sync)
}

#[test]
fn a_stop_is_saved() {
    let (_dir, mut core, mut sync) = playing();
    core.step(Input::Stop, Instant::now());
    sync.note(core.queue(), Sound::On, || core.kept());

    assert!(sync.pending);
}

#[test]
fn closing_tries_again_after_a_failed_save() {
    let (_dir, core, mut sync) = playing();
    sync.missed(Aim::Save, &Error::Navidrome("away".to_string()));

    assert!(sync.unsent(&core.kept()));
}

/// The Wi-Fi is away as the person pauses: the pause is saved once it is back.
#[test]
fn a_failed_save_is_tried_again_later() {
    let (_dir, mut core, mut sync) = playing();
    let now = Instant::now();
    sync.saved = Some(now);
    sync.missed(Aim::Save, &Error::Navidrome("away".to_string()));
    assert!(!sync.save_due(now + SAVE_EVERY), "asked without a pause");
    assert!(sync.save_due(now + RETRY_EVERY));

    core.step(Input::Stop, now);
    sync.note(core.queue(), Sound::On, || core.kept());
    assert!(sync.save_due(now + SAVE_EVERY), "something new waits");
}

/// What changed while a save was on its way is not that save's failure.
#[test]
fn a_change_during_a_failed_save_waits_its_turn() {
    let (_dir, _, mut sync) = playing();
    let now = Instant::now();
    (sync.saved, sync.pending) = (Some(now), true);
    sync.missed(Aim::Save, &Error::Navidrome("away".to_string()));

    assert!(sync.save_due(now + SAVE_EVERY));
}
