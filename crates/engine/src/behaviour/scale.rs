//! Many sources at once: the cap, sources nobody hears, loops that come round.

use super::*;
use crate::scene::{Scene, Source};

/// Sources a scene may hold.
const MAX: usize = crate::stage::MAX_SOURCES;

#[test]
fn one_voice_too_many_drops_the_quietest() {
    let dir = crate::testwav::dir("cap");
    let path = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();
    let sources: Vec<Source> = (0..=MAX)
        .map(|index| {
            let id = format!("v{index}");
            voice(&path, &id, 1.0 - index as f32 * 0.003)
        })
        .collect();

    sing(&engine, sources, 0.05);
    let _ = render(&engine, 0.3);
    let _ = std::fs::remove_dir_all(dir);

    let ids = heard_ids(&engine);
    assert_eq!(ids.len(), MAX);
    assert!(!ids.contains(&format!("v{MAX}")), "the quietest stayed");
}

#[test]
fn a_source_nobody_hears_keeps_its_time() {
    let dir = crate::testwav::dir("virtual");
    let path = tone_at(&dir, "a", 4, A_HZ);
    let engine = engine();
    let quiet = Source {
        gain: 1e-5,
        ..Source::new("x", track(&path, "a"))
    };

    engine.set(Scene {
        sources: vec![quiet.clone()],
        glide_s: 0.0,
    });
    let _ = render(&engine, 1.0);
    engine.set(Scene {
        sources: vec![Source { gain: 1.0, ..quiet }],
        glide_s: 0.0,
    });
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    // It went on as if heard: a second in when it was raised, and it sounds now.
    let position = engine.status().position_s;
    assert!((position - 1.5).abs() < 0.05, "at {position} s");
    assert!(at(&out, A_HZ, 0.4) > THERE, "silent after it was raised");
}

#[test]
fn a_looping_voice_comes_round_without_a_gap() {
    let dir = crate::testwav::dir("seam");
    let path = tone_at(&dir, "a", 1, A_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&path, "a", 1.0)], 0.0);
    let out = render(&engine, 2.5);
    let _ = std::fs::remove_dir_all(dir);

    // The longest run of silent frames once it sounds: a sine has single zero crossings.
    let first = out
        .chunks(2)
        .position(|frame| frame[0] != 0.0)
        .expect("silence");
    let (mut run, mut longest) = (0, 0);
    let mut at = 0;
    for (index, frame) in out[first * 2..].chunks(2).enumerate() {
        run = if frame[0] == 0.0 { run + 1 } else { 0 };
        if run > longest {
            (longest, at) = (run, first + index);
        }
    }
    assert!(
        longest < 3,
        "{longest} silent frames at a seam, ending at frame {at}"
    );
}
