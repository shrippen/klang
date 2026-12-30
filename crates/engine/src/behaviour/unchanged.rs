//! "Unchanged": with a neutral chain at the file's rate, the file's values come out of the
//! mix as they went in, and `Status::signal` says when they do not.

use std::path::Path;

use klang_dsp::DspSettings;
use klang_dsp::settings::LimiterSettings;

use super::{solo, track};
use crate::{Config, Engine, Samples, Signal};

/// Frames compared.
const FRAMES: usize = 4096;
/// Frames written: the source still plays when its status is read.
const WRITTEN: usize = 4 * FRAMES;
/// The limiter's look-ahead, which delays also while it is off: 5 ms.
const LOOKAHEAD_S: f64 = 0.005;

/// Full volume, and the sound as klang ships it: neutral, the limiter on.
fn neutral(rate: u32) -> Engine {
    with(DspSettings::default(), rate)
}

fn with(dsp: DspSettings, rate: u32) -> Engine {
    let config = Config {
        volume: 1.0,
        dsp,
        ..Config::default()
    };
    Engine::offline(config, rate)
}

/// The chain with the limiter off: nothing but the delay.
fn open(rate: u32) -> Engine {
    let limiter = LimiterSettings {
        enabled: false,
        ..LimiterSettings::default()
    };
    let dsp = DspSettings {
        limiter,
        ..DspSettings::default()
    };
    with(dsp, rate)
}

/// The values at half: below the limiter's ceiling.
fn quiet(bits: u32) -> Vec<i32> {
    values(bits).into_iter().map(|value| value / 2).collect()
}

/// Stereo values of `bits`, both ends of its range among them.
fn values(bits: u32) -> Vec<i32> {
    let top = (1i64 << (bits - 1)) - 1;
    let mut state = 0x9E37_79B9u32;
    let mut values = vec![top as i32, -top as i32 - 1, 1, -1];
    while values.len() < WRITTEN * 2 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        values.push((state as i32) >> (32 - bits));
    }
    values
}

/// A stereo PCM WAV of `bits` holding `values`.
fn wav(path: &Path, rate: u32, bits: u32, values: &[i32]) {
    let bytes = (bits / 8) as usize;
    let data = values.len() * bytes;
    let block = 2 * bytes as u16;
    let mut out = Vec::from(*b"RIFF");
    out.extend((36 + data as u32).to_le_bytes());
    out.extend(*b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(block)).to_le_bytes());
    out.extend(block.to_le_bytes());
    out.extend((bits as u16).to_le_bytes());
    out.extend(*b"data");
    out.extend((data as u32).to_le_bytes());
    for value in values {
        out.extend(&value.to_le_bytes()[..bytes]);
    }
    std::fs::write(path, out).unwrap();
}

/// What `engine` renders of the file, after the chain's delay.
fn rendered(engine: &Engine, rate: u32) -> Vec<f32> {
    let delay = (f64::from(rate) * LOOKAHEAD_S) as usize;
    let out = engine.render(FRAMES + delay).expect("offline");
    out[delay * 2..][..FRAMES * 2].to_vec()
}

#[test]
fn a_file_comes_out_value_for_value() {
    for (bits, rate) in [(16, 44_100), (24, 48_000), (24, 96_000)] {
        // Full scale needs the limiter off; below its ceiling it may stay on.
        compare(open(rate), rate, bits, &values(bits));
        compare(neutral(rate), rate, bits, &quiet(bits));
    }
}

fn compare(engine: Engine, rate: u32, bits: u32, values: &[i32]) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("exact.wav");
    wav(&path, rate, bits, values);
    solo(&engine, track(&path, "exact"));

    let scale = (1u32 << (bits - 1)) as f64;
    let out = rendered(&engine, rate);
    let off = out
        .iter()
        .zip(values)
        .filter(|(out, value)| f64::from(**out) * scale != f64::from(**value))
        .count();
    assert_eq!(off, 0, "{bits} bit at {rate} Hz");

    let signal = engine.status().signal.expect("a signal");
    let plain = Signal {
        rate,
        level: 1.0,
        correction: 1.0,
        ..signal
    };
    assert_eq!(signal, plain);
    assert!(!signal.between && !signal.joined && !signal.stretched && !signal.limited);
    assert_eq!(
        (signal.file.codec, signal.file.samples, signal.file.channels),
        ("PCM", Samples::Int(bits), 2)
    );
    assert_eq!(signal.file.rate, rate);
}

/// Longer than the limiter takes to come back after the burst (about 1 s).
const RECOVERED: usize = 2 * 44_100;

/// Once the limiter acted it stays told, until a jump or another song.
#[test]
fn the_limiter_is_told_for_the_song_it_acted_on() {
    let dir = tempfile::tempdir().unwrap();
    let loud = dir.path().join("loud.wav");
    let soft = dir.path().join("soft.wav");
    // A full-scale burst, then silence.
    let mut burst = vec![0; WRITTEN * 2];
    burst[..FRAMES].copy_from_slice(&values(16)[..FRAMES]);
    wav(&loud, 44_100, 16, &burst);
    wav(&soft, 44_100, 16, &quiet(16));
    let limited = |engine: &Engine| engine.status().signal.expect("a signal").limited;

    let engine = neutral(44_100);
    solo(&engine, track(&loud, "loud"));
    engine.render(FRAMES).unwrap();
    assert!(limited(&engine));
    engine.render(FRAMES).unwrap();
    assert!(limited(&engine), "held over the silence after the burst");

    engine.seek(0.2);
    engine.render(FRAMES).unwrap();
    assert!(!limited(&engine), "a jump");

    // Another song while the limiter still comes back: its start is turned down too.
    engine.seek(0.0);
    engine.render(FRAMES).unwrap();
    solo(&engine, track(&soft, "soft"));
    engine.render(FRAMES).unwrap();
    assert!(limited(&engine), "still recovering");

    // Once it is back, the next song is not blamed.
    solo(&engine, track(&loud, "again"));
    engine.render(FRAMES).unwrap();
    engine.render(RECOVERED).unwrap();
    solo(&engine, track(&soft, "after"));
    engine.render(FRAMES).unwrap();
    assert!(!limited(&engine), "another song");
}

#[test]
fn the_signal_tells_what_is_done_to_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("told.wav");
    wav(&path, 44_100, 16, &values(16));

    // Another rate than the file's.
    let engine = neutral(48_000);
    solo(&engine, track(&path, "told"));
    engine.render(1).unwrap();
    let signal = engine.status().signal.unwrap();
    assert_eq!((signal.file.rate, signal.rate), (44_100, 48_000));

    // The output moved on: the deck is read between its frames.
    let engine = neutral(44_100);
    solo(&engine, track(&path, "told"));
    engine.render(1).unwrap();
    assert!(!engine.status().signal.unwrap().between);
    engine.move_to(48_000);
    engine.render(1).unwrap();
    assert!(engine.status().signal.unwrap().between);

    // ReplayGain and tempo.
    let engine = neutral(44_100);
    let mut quieter = track(&path, "told");
    quieter.gain_db = -6.0;
    solo(&engine, quieter);
    engine.set_tempo(1.5);
    engine.render(1).unwrap();
    let signal = engine.status().signal.unwrap();
    assert!(signal.correction < 1.0 && signal.stretched);

    // Another source sounding too.
    let engine = neutral(44_100);
    let mut both = solo(&engine, track(&path, "told"));
    both.push(crate::Source::new("other", track(&path, "other")));
    super::sing(&engine, both, 0.0);
    engine.render(1).unwrap();
    assert!(engine.status().signal.unwrap().joined);
}

/// ALAC names its depth only in its own header ("magic cookie"): read from there it is told
/// as whole numbers, and they arrive. The fixtures are ffmpeg's: the left channel a ramp,
/// the right its mirror, in 24 bit with the low byte used.
#[test]
fn alac_tells_its_depth_and_arrives_whole() {
    for (bits, name) in [
        (16, "alac16.m4a"),
        (24, "alac24.m4a"),
        (16, "alac16.caf"),
        (24, "alac24.caf"),
    ] {
        let engine = neutral(44_100);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join(name);
        solo(&engine, track(&path, name));

        let scale = (1u32 << (bits - 1)) as f64;
        let off = rendered(&engine, 44_100)
            .chunks(2)
            .enumerate()
            .filter(|(frame, out)| {
                let mut value = (frame * 3 % 2000) as i32 - 1000;
                if bits == 24 {
                    value = value * 256 + (frame % 251) as i32;
                }
                let heard = [f64::from(out[0]) * scale, f64::from(out[1]) * scale];
                heard != [f64::from(value), f64::from(-value)]
            })
            .count();
        assert_eq!(off, 0, "{name}");

        let file = engine.status().signal.expect("a signal").file;
        assert_eq!(
            (file.codec, file.samples),
            ("ALAC", Samples::Int(bits)),
            "{name}"
        );
    }
}

/// A gliding level and ReplayGain correction arrive at their target, whatever it is: left
/// short of it the badge would name a fade and a gain for good.
#[test]
fn a_level_and_a_correction_reach_their_target() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("long.wav");
    wav(&path, 44_100, 16, &values(16).repeat(120));
    let settled = |engine: &Engine| {
        engine.render(20 * 44_100).unwrap();
        let signal = engine.status().signal.expect("a signal");
        (signal.level, signal.correction)
    };

    for target in [1.0, 0.5] {
        let engine = neutral(44_100);
        let mut source = crate::Source::new("fading", track(&path, "fading"));
        source.gain = target;
        super::sing(&engine, vec![source.clone()], 2.0);
        assert_eq!(settled(&engine), (target, 1.0));

        source.track.gain_db = -6.0;
        super::sing(&engine, vec![source], 2.0);
        assert_eq!(settled(&engine), (target, klang_dsp::db(-6.0)));
    }
}

/// Frames the mix renders at once.
const BLOCK: usize = 512;

/// A gapless change falls inside a block: what the limiter did before the new song is not
/// the new one's.
#[test]
fn the_song_before_is_not_blamed_on_the_next() {
    let dir = tempfile::tempdir().unwrap();
    let ends_loud = dir.path().join("ends_loud.wav");
    let soft = dir.path().join("soft.wav");
    // Ends 400 frames into a block, one full-scale frame shortly after the block began.
    let mut old = vec![1000; (10 * BLOCK + 400) * 2];
    old[(10 * BLOCK + 60) * 2..][..2].fill(i32::from(i16::MAX));
    wav(&ends_loud, 44_100, 16, &old);
    wav(&soft, 44_100, 16, &quiet(16));
    // The same, playing on: the peak does make the limiter act.
    let plays_on = dir.path().join("plays_on.wav");
    wav(
        &plays_on,
        44_100,
        16,
        &[old.clone(), vec![1000; 8 * BLOCK]].concat(),
    );
    // A release this short is over before the old song is.
    let mut dsp = DspSettings::default();
    dsp.limiter.release_ms = 0.1;

    for next in [false, true] {
        let engine = with(dsp.clone(), 44_100);
        let first = if next { &ends_loud } else { &plays_on };
        let mut lineup = solo(&engine, track(first, "old"));
        if next {
            super::follow(
                &engine,
                &mut lineup,
                track(&soft, "soft"),
                super::Join::Gapless,
            );
        }
        engine.render(14 * BLOCK).unwrap();

        let status = engine.status();
        match next {
            false => assert!(status.signal.expect("a signal").limited, "it did act"),
            true => {
                assert_eq!(status.playing.as_deref(), Some("soft"));
                assert!(
                    !status.signal.expect("a signal").limited,
                    "the old song's peak"
                );
            }
        }
    }
}

/// Switched off and faded out the limiter alters nothing: it is no reason any more.
#[test]
fn a_limiter_switched_off_is_not_told() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("loud.wav");
    wav(&path, 44_100, 16, &values(16).repeat(8));
    let engine = neutral(44_100);
    solo(&engine, track(&path, "loud"));
    engine.render(FRAMES).unwrap();
    assert!(engine.status().signal.unwrap().limited);

    let mut off = DspSettings::default();
    off.limiter.enabled = false;
    engine.set_dsp(&off);
    engine.render(FRAMES).unwrap();
    assert!(!engine.status().signal.unwrap().limited);
}

/// In a pause nothing is rendered, so the fade out of the limiter never runs: switching it
/// off takes the reason away at once.
#[test]
fn a_limiter_switched_off_in_a_pause_is_not_told() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("loud.wav");
    wav(&path, 44_100, 16, &values(16).repeat(8));
    let engine = neutral(44_100);
    solo(&engine, track(&path, "loud"));
    engine.render(FRAMES).unwrap();
    engine.pause();
    engine.render(FRAMES).unwrap();
    assert!(engine.status().signal.unwrap().limited, "paused");

    let mut off = DspSettings::default();
    off.limiter.enabled = false;
    engine.set_dsp(&off);
    engine.render(FRAMES).unwrap();
    assert!(!engine.status().signal.unwrap().limited, "off");
}
