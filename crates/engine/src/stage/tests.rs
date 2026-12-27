//! The stage on its own: which sources hold a deck.

use super::*;
use crate::deck::Decoding;
use crate::testwav::{RATE, dir, tone_at};

fn stage() -> Stage {
    Stage::new(
        Opener {
            rate: RATE,
            decoding: Decoding::Inline,
        },
        klang_dsp::Hearing::Speakers,
    )
}

/// Renders `seconds` the way the mixer does, block by block.
fn play(stage: &mut Stage, seconds: f64) {
    const BLOCK: usize = 512;
    let mut out = vec![0.0; BLOCK * 2];
    let mut scratch = vec![0.0; BLOCK * 2];
    for _ in 0..(seconds * f64::from(RATE)) as usize / BLOCK {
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
}

#[test]
fn a_source_nobody_hears_gives_up_its_deck_and_takes_it_back() {
    let dir = dir("stagevirtual");
    let path = tone_at(&dir, "a", 4, 440.0);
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
    });
    play(&mut stage, 0.2);
    let quiet = stage.lives[0].is_virtual();
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.0,
    });
    play(&mut stage, 0.1);
    let heard = !stage.lives[0].is_virtual();
    let _ = std::fs::remove_dir_all(dir);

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
    let dir = dir("stagecurve");
    let mut stage = stage();
    let source = Source::new("a", tone_track(&dir, 30));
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
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        !gave_up,
        "the incoming source gave up its deck at the start of its curve"
    );
}

#[test]
fn a_quiet_loop_of_unknown_length_comes_round() {
    let dir = dir("stagequietloop");
    let mut stage = pool_stage();
    let source = Source {
        gain: 1e-5,
        ending: Ending::Loop,
        ..Source::new("a", tone_track(&dir, 1))
    };
    stage.set(Scene {
        sources: vec![source],
        glide_s: 0.0,
    });
    play(&mut stage, 3.0);
    let position = stage.lives[0].position();
    let _ = std::fs::remove_dir_all(dir);
    assert!(position < 1.0, "a 1 s loop at {position} s");
}

#[test]
fn a_source_heard_again_is_where_its_time_says() {
    let dir = dir("stagecatchup");
    let mut stage = pool_stage();
    let source = Source {
        gain: 1e-5,
        ..Source::new("a", tone_track(&dir, 6))
    };
    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
    });
    // Real time, so the pool has the file open before it goes quiet.
    for _ in 0..10 {
        play(&mut stage, 0.05);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Where its time stood when it was raised.
    let (was, then) = (stage.lives[0].position(), stage.clock);
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.0,
    });
    // As fast as it goes: a fresh deck that waits for the pool falls behind the clock.
    play(&mut stage, 0.5);
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        play(&mut stage, 0.02);
    }

    let live = &stage.lives[0];
    let expected = was + (stage.clock - then) as f64 / f64::from(RATE);
    let position = live.position();
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        (position - expected).abs() < 0.02,
        "at {position} s, its time says {expected} s"
    );
}

#[test]
fn a_source_heard_again_glides_in_from_where_it_was() {
    let dir = dir("stageglidein");
    let mut stage = pool_stage();
    let source = Source {
        gain: 1e-5,
        ..Source::new("a", tone_track(&dir, 60))
    };
    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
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
    });

    // As fast as it goes, so catching up takes many blocks; then the first sound heard.
    // Bounded by time, not blocks: a loaded machine gives the pool its deck late. A
    // millisecond per block keeps five seconds within the file's minute.
    const BLOCK: usize = 512;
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
    let _ = std::fs::remove_dir_all(dir);

    let first = first.expect("never heard");
    assert!(first.abs() < 0.005, "it set in at {first}");
}

#[test]
fn a_quiet_source_put_into_a_mix_is_heard_again() {
    let dir = dir("stagemixback");
    let mut stage = stage();
    let a = Source {
        gain: 1e-5,
        ..Source::new("a", tone_track(&dir, 6))
    };
    stage.set(Scene {
        sources: vec![a.clone()],
        glide_s: 0.0,
    });
    play(&mut stage, 0.3);
    let quiet = stage.lives[0].is_virtual();

    // Raised, and set to lead out into b, which begins a second later.
    let b = Source {
        begin: Begin::At {
            source: "a".into(),
            at_s: 1.3,
        },
        ..Source::new("b", tone_track(&dir, 6))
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
    });
    play(&mut stage, 0.2);
    let heard = !stage
        .lives
        .iter()
        .find(|live| live.source.id == "a")
        .unwrap()
        .is_virtual();
    let _ = std::fs::remove_dir_all(dir);
    assert!(quiet, "it never went quiet");
    assert!(heard, "raised into a mix, it stayed silent");
}
