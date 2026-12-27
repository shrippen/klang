use std::time::Instant;

use klang_navidrome::Song;

use super::*;
use crate::core::{Core, Pause, Tuning};
use crate::{Loudness, Start};

fn song(id: &str) -> Song {
    Song {
        id: id.into(),
        duration_s: 200,
        ..Song::default()
    }
}

/// A core whose first song plays, and a sync that began with it.
fn playing() -> (Core, Sync) {
    let mut core = Core::new(Tuning {
        loudness: Loudness::Off,
        crossfade_s: 0.0,
        ambience: true,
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
            song: song("a"),
            path: "a.flac".into(),
            growing: None,
        },
        Instant::now(),
    );
    let file = std::env::temp_dir().join(format!("klang-sync-{}/queue.yaml", std::process::id()));
    let sync = Sync::open(&file, core.queue(), &core.kept(), "here".to_string());

    (core, sync)
}

#[test]
fn a_stop_is_saved() {
    let (mut core, mut sync) = playing();
    core.step(Input::Stop, Instant::now());
    sync.note(core.queue(), Sound::On, || core.kept());

    assert!(sync.pending);
}

#[test]
fn closing_tries_again_after_a_failed_save() {
    let (core, mut sync) = playing();
    sync.pending = true;
    sync.failed(&Error::Navidrome("away".to_string()));

    sync.pending = true;
    assert!(sync.unsent(&core.kept()));
}
