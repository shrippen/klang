//! The output changes while music plays: another rate, another layout, another device.

use std::time::{Duration, Instant};

use klang_dsp::Layout;

use super::*;
use crate::deck::{Decoding, Opener};
use crate::mix::{BLOCK, Mixer};
use crate::{Command, Denied, Error, Event as Told, Rates, Sharing};

/// The other common rate.
const OTHER: u32 = 44_100;
/// `hz` rendered at `OTHER` and measured as if at `RATE`.
const SHIFT: f32 = RATE as f32 / OTHER as f32;
/// Plays to nowhere, at the speed of time.
const SILENT: &str = "alsa:null";

/// `seconds` of the output at the other rate.
fn other(engine: &Engine, seconds: f64) -> Vec<f32> {
    engine
        .render((seconds * f64::from(OTHER)) as usize)
        .expect("an offline engine renders")
}

#[test]
fn another_rate_plays_on_from_there_at_the_same_pitch() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.0);
    engine.move_to(OTHER);
    let out = other(&engine, 1.0);

    assert!(at(&out, A_HZ * SHIFT, 0.5) > THERE, "another pitch");
    let status = engine.status();
    assert_eq!(status.rate, OTHER);
    assert!(
        (status.position_s - 2.0).abs() < 0.03,
        "at {} s",
        status.position_s
    );
    assert_eq!(events(&engine), vec![Event::Started { id: "a".into() }]);
}

#[test]
fn a_mix_goes_on_at_another_rate() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(1.0));
    let _ = render(&engine, 2.5);
    engine.move_to(OTHER);
    let out = other(&engine, 1.0);

    // Half way through: both are heard; the mix ends when it would have ended.
    assert!(at(&out, A_HZ * SHIFT, 0.1) > THERE, "A left at once");
    assert!(at(&out, B_HZ * SHIFT, 0.1) > THERE, "B left at once");
    assert!(at(&out, A_HZ * SHIFT, 0.6) < THERE, "A stayed");
    let position = engine.status().position_s;
    assert!((position - 1.5).abs() < 0.03, "B at {position} s");
    let ended = Event::Ended { id: "a".into() };
    assert!(events(&engine).contains(&ended), "the mix never ended");
}

#[test]
fn another_layout_fills_its_channels() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.0);
    engine.set_output(None, Sharing::Shared, Rates::Fixed, Layout::Surround51);
    let out = render(&engine, 1.0);

    let channels = Layout::Surround51.channels();
    assert_eq!(engine.status().layout, Layout::Surround51);
    assert_eq!(out.len() % channels, 0);
    let from = frames(0.5) * channels;
    let loudest = out[from..].iter().fold(0.0, |a: f32, b| a.max(b.abs()));
    assert!(loudest > THERE, "silence");
    let position = engine.status().rendered_s;
    assert!((position - 2.0).abs() < 0.03, "at {position} s");
}

#[test]
fn the_render_thread_moves_to_another_output() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 20, A_HZ);
    let config = Config {
        device: Some(SILENT.into()),
        volume: 1.0,
        ..Config::default()
    };
    let engine = Engine::start(config).expect("the silent device");
    solo(&engine, track(&a, "a"));
    wait(&engine, "the song", |status| status.position_s > 0.3);

    engine.set_output(
        Some(SILENT.into()),
        Sharing::Shared,
        Rates::Fixed,
        Layout::Quad,
    );
    wait(&engine, "the layout", |status| {
        status.layout == Layout::Quad
    });
    let then = engine.status().position_s;
    wait(&engine, "the song after", |status| {
        status.position_s > then + 0.3
    });

    assert!(then > 0.25, "it began anew, at {then} s");
    assert_eq!(events(&engine), vec![Event::Started { id: "a".into() }]);
}

/// `alsa:null` is no card: asked for alone it is shared, and the engine says why.
#[test]
fn what_cannot_be_had_alone_is_shared_from_the_start() {
    let config = Config {
        device: Some(SILENT.into()),
        sharing: Sharing::Exclusive,
        ..Config::default()
    };
    let engine = Engine::start(config).expect("shared instead");

    let open = engine.status().output.expect("an output");
    assert_eq!((open.id.as_str(), open.sharing), (SILENT, Sharing::Shared));
    assert_eq!(events(&engine), vec![refused()]);
}

#[test]
fn asking_for_the_card_alone_in_vain_plays_on() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 20, A_HZ);
    let config = Config {
        device: Some(SILENT.into()),
        volume: 1.0,
        ..Config::default()
    };
    let engine = Engine::start(config).expect("the silent device");
    solo(&engine, track(&a, "a"));
    wait(&engine, "the song", |status| status.position_s > 0.3);

    engine.set_output(
        Some(SILENT.into()),
        Sharing::Exclusive,
        Rates::Follow,
        Layout::Stereo,
    );
    let then = engine.status().position_s;
    wait(&engine, "the song after", |status| {
        status.position_s > then + 0.3
    });

    let open = engine.status().output.expect("an output");
    assert_eq!(open.sharing, Sharing::Shared);
    let started = Event::Started { id: "a".into() };
    assert_eq!(events(&engine), vec![started, refused()]);
}

fn refused() -> Event {
    Event::OutputFailed {
        why: Error::NotExclusive(Denied::NoCard).to_string(),
        denied: Some(Denied::NoCard),
    }
}

/// Also the same device again reads as a new output. Opens the silent device only.
#[test]
fn every_output_opened_is_counted() {
    let config = Config {
        device: Some(SILENT.into()),
        ..Config::default()
    };
    let engine = Engine::start(config).expect("the silent device");
    assert_eq!(engine.status().openings, 1);
    engine.set_output(
        Some(SILENT.into()),
        Sharing::Shared,
        Rates::Fixed,
        Layout::Stereo,
    );
    wait(&engine, "the output again", |status| status.openings == 2);
}

#[test]
fn another_rate_comes_in_without_a_click() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    for rate in [OTHER, 96_000] {
        let engine = engine();
        solo(&engine, track(&a, "a"));
        // Not on a zero crossing.
        let _ = render(&engine, 1.0013);
        engine.move_to(rate);
        let out = render(&engine, 0.2);
        let step = steepest(&out);
        assert!(step < MAX_STEP, "a step of {step} at {rate} Hz");
        assert!(peak(&out, frames(0.1), WINDOW) > THERE, "silence");
    }
}

#[test]
fn a_mix_keeps_its_bass_down_at_another_rate() {
    const BASS_HZ: f32 = 60.0;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, BASS_HZ);
    let b = tone_at(dir.path(), "b", 4, B_HZ);
    let engine = engine();
    let mut plan = Plan::crossfade(3.0, 2.0);
    plan.outgoing.volume.fill(1.0);
    plan.outgoing.bass_db.fill(-26.0);
    plan.incoming.volume.fill(0.0);

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Plan(plan));
    let _ = render(&engine, 1.5);
    let before = peak(&render(&engine, 0.1), 0, frames(0.1));
    engine.move_to(OTHER);
    let after = peak(&other(&engine, 0.2), 0, WINDOW * 4);

    assert!(before > 0.005, "no bass at all: {before}");
    assert!(after < before * 1.5, "{before} before, {after} after");
}

/// The decks decode beside the render thread: until they have something, time stands.
#[test]
fn nothing_is_skipped_while_the_decks_open() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 10, A_HZ);
    let (events, _told) = crossbeam_channel::unbounded::<Told>();
    let opener = Opener {
        rate: RATE,
        decoding: Decoding::Pool,
    };
    let config = Config {
        volume: 1.0,
        ..Config::default()
    };
    let mut mixer = Mixer::new(opener, Layout::Stereo, &config, events);
    let _ = mixer.handle(Command::Set(Scene {
        sources: vec![Source::new("a", track(&a, "a"))],
        glide_s: 0.0,
        hurry: None,
    }));
    let mut status = crate::Status::default();
    while status.position_s < 1.0 {
        let _ = mixer.render(|_| ());
        mixer.publish(&mut status, 0);
        std::thread::sleep(Duration::from_millis(2));
    }

    let before = status.position_s;
    mixer.move_to(OTHER, Layout::Stereo);
    // As fast as the render thread fills an empty ring.
    let mut silent = 0;
    while mixer.render(|_| ()).iter().all(|sample| *sample == 0.0) {
        silent += 1;
        assert!(silent < 1000, "never heard again");
        std::thread::sleep(Duration::from_millis(1));
    }
    mixer.publish(&mut status, 0);

    let skipped = status.position_s - before;
    // The filters find in unheard.
    let few = 4.0 * BLOCK as f64 / f64::from(OTHER);
    assert!(skipped < few, "{skipped} s skipped");
}

#[test]
fn a_song_still_loading_plays_on_at_another_rate() {
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(download.whole.len() * 3 / 4);

    solo(&engine, download.track());
    let _ = render(&engine, 2.0);
    engine.move_to(OTHER);
    let out = other(&engine, 3.0);
    let position = engine.status().position_s;

    for second in [0.1, 1.0, 2.5] {
        assert!(
            at(&out, A_HZ * SHIFT, second) > THERE,
            "silent at {second} s"
        );
    }
    assert!((position - 5.0).abs() < 0.05, "at {position} s");
}

#[test]
fn a_song_still_loading_does_not_hold_up_another() {
    let dir = tempfile::tempdir().unwrap();
    let b = tone_at(dir.path(), "b", 10, B_HZ);
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(download.whole.len() * 3 / 4);

    let both = vec![
        Source::new("g", download.track()),
        Source::new("b", track(&b, "b")),
    ];
    sing(&engine, both, 0.0);
    let _ = render(&engine, 1.0);
    engine.move_to(OTHER);
    let out = other(&engine, 1.5);

    assert!(at(&out, B_HZ * SHIFT, 1.0) > THERE, "the other waits too");
}

#[test]
fn a_fade_into_a_song_still_loading_stays_heard() {
    let dir = tempfile::tempdir().unwrap();
    let b = tone_at(dir.path(), "b", 10, B_HZ);
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(download.whole.len() * 3 / 4);

    sing(&engine, vec![Source::new("b", track(&b, "b"))], 0.0);
    let _ = render(&engine, 1.0);
    sing(&engine, vec![Source::new("g", download.track())], 1.0);
    let _ = render(&engine, 0.5);
    engine.move_to(OTHER);
    let out = other(&engine, 6.0);

    assert!(at(&out, A_HZ * SHIFT, 5.0) > THERE, "silent while it loads");
}

#[test]
fn a_far_lower_rate_plays_on() {
    // More than the four frames the interpolation holds, per frame of the output.
    const HIGH: u32 = 192_000;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let engine = engine();
    engine.move_to(HIGH);
    solo(&engine, track(&a, "a"));
    let _ = engine.render(HIGH as usize);
    engine.move_to(OTHER);
    let out = other(&engine, 1.0);
    let position = engine.status().position_s;

    assert!(at(&out, A_HZ * SHIFT, 0.5) > THERE, "silent");
    assert!((position - 2.0).abs() < 0.05, "at {position} s");
}

/// Only what sounds is read between its frames; what waits opens anew.
#[test]
fn the_next_song_is_clean_at_another_rate() {
    const TREBLE_HZ: f32 = 15_000.0;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let b = tone_at(dir.path(), "b", 4, TREBLE_HZ);
    let level = |out: &[f32]| at(out, TREBLE_HZ * SHIFT, 2.0);

    let engine = engine();
    engine.move_to(OTHER);
    solo(&engine, track(&b, "b"));
    let clean = level(&other(&engine, 3.0));

    let engine = super::engine();
    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let _ = render(&engine, 1.0);
    engine.move_to(OTHER);
    let next = level(&other(&engine, 3.0));

    // Interpolated it loses over a tenth.
    assert!(next > 0.98 * clean, "{next} instead of {clean}");
}

/// Files at another rate than the output's, as a CD's on most devices.
#[test]
fn a_gapless_song_follows_at_another_rate_too() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    for rate in [OTHER, 96_000] {
        let engine = engine();
        engine.move_to(rate);
        let mut lineup = solo(&engine, track(&a, "a"));
        follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
        let out = engine.render(rate as usize * 3 / 2).expect("offline");

        let seam = rate as usize;
        let gap = (seam / 2..seam * 7 / 5)
            .step_by(STEP)
            .filter(|&frame| peak(&out, frame, STEP * 2) < THERE)
            .count();
        assert_eq!(gap * STEP, 0, "frames of silence at {rate} Hz");
    }
}

/// One tone cut in two files where it is loud: a silent frame between them would click.
#[test]
fn a_gapless_seam_misses_no_frame() {
    // Its first second ends a quarter turn past zero, at the peak.
    const HZ: f32 = 440.25;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, HZ);
    let b = crate::testwav::tone_from(dir.path(), "b", 1, HZ, RATE);
    let engine = engine();
    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let out = render(&engine, 1.5);

    let step = steepest(&out[frames(0.5) * 2..]);
    assert!(step < MAX_STEP, "a step of {step} at the seam");
}

/// The song playing when the rate changes is read between its frames, its last one too:
/// that must lead on to the next song, not down to silence.
#[test]
fn the_first_seam_after_a_change_of_rate_does_not_click() {
    // Its first second ends a quarter turn past zero, at the peak.
    const HZ: f32 = 440.25;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, HZ);
    let b = crate::testwav::tone_from(dir.path(), "b", 1, HZ, RATE);
    let engine = engine();
    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let _ = render(&engine, 0.5);
    engine.move_to(OTHER);
    let out = other(&engine, 1.0);

    let step = steepest(&out);
    assert!(step < MAX_STEP, "a step of {step} at the seam");
}

/// The largest step between two frames of the left channel.
fn steepest(out: &[f32]) -> f32 {
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    left.windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

/// Until `done`, 5 s at most.
fn wait(engine: &Engine, what: &str, done: impl Fn(&crate::Status) -> bool) {
    let limit = Instant::now() + Duration::from_secs(5);
    while !done(&engine.status()) {
        assert!(Instant::now() < limit, "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}
