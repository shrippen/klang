//! The stage on its own: which sources hold a deck.

use super::*;
use crate::deck::Decoding;
use crate::testwav::{RATE, tone_at};

fn stage() -> Stage {
    Stage::new(
        Opener {
            rate: RATE,
            decoding: Decoding::Inline,
        },
        klang_dsp::Hearing::Speakers,
    )
}

const BLOCK: usize = 512;
/// How long a test waits for the pool at most: ample on a loaded machine.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);

/// Renders `seconds` the way the mixer does, block by block.
fn play(stage: &mut Stage, seconds: f64) {
    for _ in 0..(seconds * f64::from(RATE)) as usize / BLOCK {
        play_block(stage);
    }
}

fn play_block(stage: &mut Stage) {
    let mut out = vec![0.0; BLOCK * 2];
    let mut scratch = vec![0.0; BLOCK * 2];
    let mut done = 0;
    while done < BLOCK {
        stage.begin_due();
        let segment = stage.segment(BLOCK - done);
        stage.fill(
            &mut out[done * 2..(done + segment) * 2],
            &mut scratch[..segment * 2],
        );
        done += segment;
        stage.advance(segment);
    }
}

/// Renders a block every five milliseconds until `done`: the pool gets its turn, and a file
/// of a minute lasts longer than `PATIENCE`.
fn wait_for(stage: &mut Stage, done: impl Fn(&Stage) -> bool) {
    let deadline = std::time::Instant::now() + PATIENCE;
    while !done(stage) {
        assert!(std::time::Instant::now() < deadline, "the pool never came");
        play_block(stage);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Renders a block; once the source has caught up, no faster than the pool delivers: a
/// deck run dry stays behind its time. Caught up: it has a signal and has moved on from
/// `was`, by more than the block it was still virtual in. A fresh deck without that
/// stands there until the pool brings frames.
fn play_heard(stage: &mut Stage, was: f64) {
    let moved = was + 1.5 * BLOCK as f64 / f64::from(RATE);
    let caught_up = |stage: &Stage| stage.signal().is_some() && stage.lives[0].position() > moved;
    let deadline = std::time::Instant::now() + PATIENCE;
    while caught_up(stage) && !stage.stocked(BLOCK) {
        assert!(std::time::Instant::now() < deadline, "the pool never came");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    play_block(stage);
}

#[test]
fn a_source_nobody_hears_gives_up_its_deck_and_takes_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = tone_at(dir.path(), "a", 4, 440.0);
    let track = crate::Track {
        id: "a".into(),
        path,
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    let mut stage = stage();
    let source = Source {
        gain: 1e-5,
        ending: Ending::Loop,
        ..Source::new("a", track)
    };

    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 0.2);
    let quiet = stage.lives[0].is_virtual();
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 0.1);
    let heard = !stage.lives[0].is_virtual();

    assert!(quiet, "an inaudible source still decodes");
    assert!(heard, "a source raised again stays silent");
}

fn pool_stage() -> Stage {
    Stage::new(
        Opener {
            rate: RATE,
            decoding: Decoding::Pool,
        },
        klang_dsp::Hearing::Speakers,
    )
}

fn tone_track(dir: &std::path::Path, seconds: u32) -> crate::Track {
    crate::Track {
        id: "a".into(),
        path: tone_at(dir, "a", seconds, 440.0),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    }
}

#[test]
fn a_source_coming_in_along_a_curve_keeps_its_deck() {
    let dir = tempfile::tempdir().unwrap();
    let mut stage = stage();
    let source = Source::new("a", tone_track(dir.path(), 30));
    let ramp = Ramp {
        plan: klang_dsp::Plan::crossfade(20.0, 20.0),
        side: Side::Incoming,
        clock: "a".into(),
    };
    stage.set(Scene {
        sources: vec![Source {
            ramps: vec![ramp],
            ..source
        }],
        glide_s: 0.0,
        hurry: None,
    });
    // Segment by segment: the curve starts at silence.
    let (mut out, mut scratch) = (vec![0.0; 2 * 64], vec![0.0; 2 * 64]);
    let mut gave_up = false;
    for _ in 0..40 {
        stage.begin_due();
        let segment = stage.segment(64);
        stage.fill(&mut out[..segment * 2], &mut scratch[..segment * 2]);
        stage.advance(segment);
        gave_up |= stage.lives[0].is_virtual();
    }
    assert!(
        !gave_up,
        "the incoming source gave up its deck at the start of its curve"
    );
}

#[test]
fn a_quiet_loop_of_unknown_length_comes_round() {
    let dir = tempfile::tempdir().unwrap();
    let mut stage = pool_stage();
    let source = Source {
        gain: 1e-5,
        ending: Ending::Loop,
        ..Source::new("a", tone_track(dir.path(), 1))
    };
    stage.set(Scene {
        sources: vec![source],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 3.0);
    let position = stage.lives[0].position();
    assert!(position < 1.0, "a 1 s loop at {position} s");
}

#[test]
fn a_source_heard_again_is_where_its_time_says() {
    let dir = tempfile::tempdir().unwrap();
    let mut stage = pool_stage();
    let source = Source {
        gain: 1e-5,
        // Long: a pool that comes late must not let the file run out while blocks pass.
        ..Source::new("a", tone_track(dir.path(), 60))
    };
    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
        hurry: None,
    });
    // Quiet once the pool has opened the file and told its length; then time passes unheard.
    wait_for(&mut stage, |stage| stage.lives[0].is_virtual());
    play(&mut stage, 0.4);
    // Where its time stood when it was raised.
    let (was, then) = (stage.lives[0].position(), stage.clock);
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.0,
        hurry: None,
    });
    // As fast as it goes: a fresh deck that waits for the pool falls behind the clock.
    for _ in 0..(0.5 * f64::from(RATE)) as usize / BLOCK {
        play_heard(&mut stage, was);
    }
    // It has a signal once it has caught up.
    wait_for(&mut stage, |stage| stage.signal().is_some());
    for _ in 0..20 {
        play_heard(&mut stage, was);
    }

    let live = &stage.lives[0];
    let expected = was + (stage.clock - then) as f64 / f64::from(RATE);
    let position = live.position();
    assert!(
        (position - expected).abs() < 0.02,
        "at {position} s, its time says {expected} s"
    );
}

#[test]
fn a_source_heard_again_glides_in_from_where_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let mut stage = pool_stage();
    let source = Source {
        gain: 1e-5,
        ..Source::new("a", tone_track(dir.path(), 60))
    };
    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
        hurry: None,
    });
    for _ in 0..10 {
        play(&mut stage, 0.05);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.5,
        hurry: None,
    });

    // As fast as it goes, so catching up takes many blocks; then the first sound heard.
    // Bounded by time, not blocks: a loaded machine gives the pool its deck late. A
    // millisecond per block keeps five seconds within the file's minute.
    let (mut out, mut scratch) = (vec![0.0; BLOCK * 2], vec![0.0; BLOCK * 2]);
    let mut first = None;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        out.fill(0.0);
        stage.begin_due();
        stage.fill(&mut out, &mut scratch);
        stage.advance(BLOCK);
        first = out.iter().copied().find(|sample| *sample != 0.0);
        if first.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    let first = first.expect("never heard");
    assert!(first.abs() < 0.005, "it set in at {first}");
}

#[test]
fn a_quiet_source_put_into_a_mix_is_heard_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut stage = stage();
    let a = Source {
        gain: 1e-5,
        ..Source::new("a", tone_track(dir.path(), 6))
    };
    stage.set(Scene {
        sources: vec![a.clone()],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 0.3);
    let quiet = stage.lives[0].is_virtual();

    // Raised, and set to lead out into b, which begins a second later.
    let b = Source {
        begin: Begin::At {
            source: "a".into(),
            at_s: 1.3,
        },
        ..Source::new("b", tone_track(dir.path(), 6))
    };
    let out = Ramp {
        plan: klang_dsp::Plan::crossfade(2.0, 2.0),
        side: Side::Outgoing,
        clock: "b".into(),
    };
    stage.set(Scene {
        sources: vec![
            Source {
                gain: 1.0,
                ramps: vec![out],
                ..a
            },
            b,
        ],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 0.2);
    let heard = !stage
        .lives
        .iter()
        .find(|live| live.source.id == "a")
        .unwrap()
        .is_virtual();
    assert!(quiet, "it never went quiet");
    assert!(heard, "raised into a mix, it stayed silent");
}

/// The first `bytes` of a file of 30 seconds, still being written.
fn loading_track(dir: &std::path::Path, bytes: usize) -> crate::Track {
    let mut track = tone_track(dir, 30);
    let mut content = std::fs::read(&track.path).unwrap();
    content.truncate(bytes);
    std::fs::write(&track.path, content).unwrap();
    let growing = crate::Growing::new();
    growing.grew(bytes as u64);
    track.growing = Some(growing);
    track.length_s = Some(30.0);
    track
}

#[test]
fn a_loading_source_heard_again_plays_before_it_is_whole() {
    // Half of it: 15 seconds, well past where it is heard again.
    const WRITTEN: usize = 3 * 1024 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let mut stage = stage();
    let source = Source {
        gain: 1e-5,
        ..Source::new("a", loading_track(dir.path(), WRITTEN))
    };
    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 0.4);
    assert!(stage.lives[0].is_virtual(), "it never went quiet");
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.0,
        hurry: None,
    });
    play(&mut stage, 0.2);

    assert!(stage.signal().is_some(), "silent until the file is whole");
    let (position, expected) = (
        stage.lives[0].position(),
        stage.clock as f64 / f64::from(RATE),
    );
    assert!(
        (position - expected).abs() < 0.02,
        "at {position} s, its time says {expected} s"
    );
}

/// A mode as Ouija: a fade of 2 s to the next song, then scenes of 0.6 s over and over.
/// The song left behind keeps its 2 s.
#[test]
fn a_leaving_source_keeps_its_fade_over_later_scenes() {
    const FADE_S: f32 = 2.0;
    const SEND_S: f64 = 0.25;
    const SENT_GLIDE_S: f32 = 0.6;
    let dir = tempfile::tempdir().unwrap();
    let mut stage = stage();
    let source = |id: &str| Source {
        ending: Ending::Loop,
        ..Source::new(id, tone_track(dir.path(), 4))
    };
    let scene = |id, glide_s| Scene {
        sources: vec![source(id)],
        glide_s,
        hurry: None,
    };
    stage.set(scene("a", 0.0));
    play(&mut stage, 0.2);

    stage.set(scene("b", FADE_S));
    let from = stage.clock;
    for _ in 0..4 {
        play(&mut stage, SEND_S);
        stage.set(scene("b", SENT_GLIDE_S));
    }

    // e^-3 over the 2 s, so far through them.
    let passed = (stage.clock - from) as f32 / RATE as f32;
    let expected = (-SETTLE * passed / FADE_S).exp();
    let old = stage.lives.iter().find(|live| live.source.id == "a");
    let level = old.expect("a still fades").now;
    assert!((level - expected).abs() < 0.02, "{level}, not {expected}");
}
