//! The output changes while music plays: another rate, another layout, another device.

use std::time::{Duration, Instant};

use klang_dsp::Layout;

use super::*;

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
    let dir = crate::testwav::dir("rate");
    let a = tone_at(&dir, "a", 4, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.0);
    engine.move_to(OTHER);
    let out = other(&engine, 1.0);
    let _ = std::fs::remove_dir_all(dir);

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
    let dir = crate::testwav::dir("rate-mix");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(1.0));
    let _ = render(&engine, 2.5);
    engine.move_to(OTHER);
    let out = other(&engine, 1.0);
    let _ = std::fs::remove_dir_all(dir);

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
    let dir = crate::testwav::dir("layout");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.0);
    engine.set_output(None, Layout::Surround51);
    let out = render(&engine, 1.0);
    let _ = std::fs::remove_dir_all(dir);

    let channels = Layout::Surround51.channels();
    assert_eq!(engine.status().layout, Layout::Surround51);
    assert_eq!(out.len() % channels, 0);
    let from = frames(0.5) * channels;
    let loudest = out[from..].iter().fold(0.0, |a: f32, b| a.max(b.abs()));
    assert!(loudest > THERE, "silence");
    let position = engine.status().position_s;
    assert!((position - 2.0).abs() < 0.03, "at {position} s");
}

#[test]
fn the_render_thread_moves_to_another_output() {
    let dir = crate::testwav::dir("device");
    let a = tone_at(&dir, "a", 20, A_HZ);
    let config = Config {
        device: Some(SILENT.into()),
        volume: 1.0,
        ..Config::default()
    };
    let engine = Engine::start(config).expect("the silent device");
    solo(&engine, track(&a, "a"));
    wait(&engine, "the song", |status| status.position_s > 0.3);

    engine.set_output(Some(SILENT.into()), Layout::Quad);
    wait(&engine, "the layout", |status| {
        status.layout == Layout::Quad
    });
    let then = engine.status().position_s;
    wait(&engine, "the song after", |status| {
        status.position_s > then + 0.3
    });
    let _ = std::fs::remove_dir_all(dir);

    assert!(then > 0.25, "it began anew, at {then} s");
    assert_eq!(events(&engine), vec![Event::Started { id: "a".into() }]);
}

/// Until `done`, 5 s at most.
fn wait(engine: &Engine, what: &str, done: impl Fn(&crate::Status) -> bool) {
    let limit = Instant::now() + Duration::from_secs(5);
    while !done(&engine.status()) {
        assert!(Instant::now() < limit, "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}
