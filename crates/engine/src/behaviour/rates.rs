//! A card open alone that follows the songs' rates, heard offline: the card is stood in
//! for, its changes are noted.

use std::path::{Path, PathBuf};

use super::*;
use crate::testwav::{dir, tone_rated};

const CD: u32 = 44_100;
const HIRES: u32 = 96_000;
/// What the card stood in for offers.
const CARD: [u32; 3] = [CD, RATE, HIRES];
const HZ: f32 = 441.0;

/// An engine at `rate` whose card offers [`CARD`] and opens at each.
fn following(rate: u32) -> Engine {
    let engine = at_rate(rate);
    engine.card(&CARD, |_| true);
    engine
}

fn at_rate(rate: u32) -> Engine {
    let config = Config {
        volume: 1.0,
        ..Config::default()
    };
    Engine::offline(config, rate)
}

/// Half a second at `rate`.
fn song(dir: &Path, name: &str, rate: u32) -> PathBuf {
    tone_rated(dir, name, rate / 2, rate, HZ)
}

/// The left channel as the file holds it.
fn samples(path: &Path) -> Vec<f32> {
    let bytes = std::fs::read(path).unwrap();
    let frames = bytes[44..].as_chunks::<4>().0;
    frames
        .iter()
        .map(|frame| f32::from(i16::from_le_bytes([frame[0], frame[1]])) / 32_768.0)
        .collect()
}

/// The frame of `out` from which `file` is heard whole and unchanged.
fn whole(out: &[f32], file: &[f32]) -> Option<usize> {
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    left.windows(file.len()).position(|window| window == file)
}

fn take(engine: &Engine, frames: usize) -> Vec<f32> {
    engine.render(frames).expect("an offline engine renders")
}

fn started(id: &str) -> Event {
    Event::Started { id: id.into() }
}

fn ended(id: &str) -> Event {
    Event::Ended { id: id.into() }
}

#[test]
fn the_same_rate_stays_gapless_and_unchanged() {
    let dir = dir("rates-same");
    let (a, b) = (song(&dir, "a", RATE), song(&dir, "b", RATE));
    let (follows, fixed) = (following(RATE), at_rate(RATE));
    let play = |engine: &Engine| {
        let mut lineup = solo(engine, track(&a, "a"));
        follow(engine, &mut lineup, track(&b, "b"), Join::Gapless);
        take(engine, RATE as usize * 3 / 2)
    };
    let (out, plain) = (play(&follows), play(&fixed));
    let file = [samples(&a), samples(&b)].concat();
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(follows.switched(), []);
    assert!(out == plain, "not as without following");
    assert!(whole(&out, &file).is_some(), "changed on the way");
}

#[test]
fn another_rate_switches_once_and_loses_no_frame() {
    let dir = dir("rates-up");
    let (a, b) = (song(&dir, "a", CD), song(&dir, "b", HIRES));
    let engine = following(CD);

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let out = take(&engine, HIRES as usize);
    let (first, second) = (samples(&a), samples(&b));
    let _ = std::fs::remove_dir_all(dir);

    let switched = engine.switched();
    let [(at, HIRES)] = switched[..] else {
        panic!("{switched:?}");
    };
    assert!(whole(&out[..at * 2], &first).is_some(), "A is not whole");
    assert!(whole(&out[at * 2..], &second).is_some(), "B is not whole");
    let seen = events(&engine);
    let told = [
        started("a"),
        ended("a"),
        started("b"),
        ended("b"),
        Event::Idle,
    ];
    assert_eq!(seen, told);
    assert_eq!(engine.status().rate, HIRES);
}

#[test]
fn from_silence_the_card_takes_the_songs_rate_first() {
    let dir = dir("rates-silence");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    let out = take(&engine, CD as usize);
    let file = samples(&a);
    let _ = std::fs::remove_dir_all(dir);

    let switched = engine.switched();
    assert!(matches!(switched[..], [(_, CD)]), "{switched:?}");
    assert!(whole(&out, &file).is_some(), "A is not whole");
}

#[test]
fn without_a_card_to_follow_with_the_rate_stays() {
    let dir = dir("rates-fixed");
    let a = song(&dir, "a", CD);
    let engine = at_rate(RATE);

    solo(&engine, track(&a, "a"));
    let _ = take(&engine, 512);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(events(&engine), [started("a")]);
    assert_eq!(engine.status().rate, RATE);
}

#[test]
fn a_mix_keeps_the_rate_and_the_next_song_switches() {
    let dir = dir("rates-mix");
    let a = song(&dir, "a", RATE);
    let b = tone_rated(&dir, "b", CD, CD, HZ);
    let c = song(&dir, "c", HIRES);
    let engine = following(RATE);

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(0.2));
    follow(&engine, &mut lineup, track(&c, "c"), Join::Gapless);
    let _ = take(&engine, RATE as usize);
    assert_eq!(engine.switched(), [], "switched in or after the mix");
    assert_eq!(engine.status().rate, RATE);
    let _ = take(&engine, RATE as usize);
    let _ = std::fs::remove_dir_all(dir);

    let switched = engine.switched();
    assert!(matches!(switched[..], [(_, HIRES)]), "{switched:?}");
}

#[test]
fn two_sources_at_once_keep_the_rate() {
    let dir = dir("rates-two");
    let (a, b) = (song(&dir, "a", CD), song(&dir, "b", CD));
    let engine = following(RATE);

    let both = vec![
        Source::new("a", track(&a, "a")),
        Source::new("b", track(&b, "b")),
    ];
    sing(&engine, both, 0.0);
    let _ = take(&engine, 4096);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), [started("a"), started("b")]);
}

#[test]
fn a_voice_keeps_the_rate() {
    let dir = dir("rates-loop");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    sing(&engine, vec![voice(&a, "a", 1.0)], 0.0);
    let out = take(&engine, 4096);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert!(peak(&out, 2048, 2048) > THERE);
}

#[test]
fn a_rate_unknown_for_long_begins_without_switching() {
    let dir = dir("rates-unknown");
    let download = Download::new(&dir);
    let engine = following(RATE);

    solo(&engine, download.track());
    let _ = render(&engine, 1.8);
    assert_eq!(events(&engine), [], "did not wait for the rate");
    let _ = render(&engine, 0.4);
    let _ = std::fs::remove_dir_all(dir);

    assert!(matches!(events(&engine)[..], [Event::Started { .. }]));
    assert_eq!(engine.switched(), []);
}

#[test]
fn a_broken_file_is_reported_at_once() {
    let dir = dir("rates-broken");
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = following(RATE);

    solo(&engine, track(&broken, "x"));
    let _ = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(failures(&engine).len(), 1);
    assert_eq!(engine.switched(), []);
}

#[test]
fn a_rate_the_card_lacks_is_converted() {
    let dir = dir("rates-lacks");
    let a = song(&dir, "a", CD);
    let engine = at_rate(RATE);
    engine.card(&[RATE, HIRES], |_| true);

    solo(&engine, track(&a, "a"));
    let out = take(&engine, 4096);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), [started("a")]);
    assert!(peak(&out, 2048, 2048) > THERE);
}

#[test]
fn a_card_that_does_not_open_plays_on_at_the_old_rate() {
    let dir = dir("rates-refused");
    let a = song(&dir, "a", RATE);
    let b = tone_rated(&dir, "b", HIRES, HIRES, HZ);
    let engine = at_rate(RATE);
    engine.card(&CARD, |rate| rate != HIRES);

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let out = take(&engine, RATE as usize);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), [started("a"), ended("a"), started("b")]);
    assert!(
        peak(&out, RATE as usize * 3 / 4, 2048) > THERE,
        "B is silent"
    );
}

#[test]
fn a_pause_while_waiting_holds_the_switch_back() {
    let dir = dir("rates-pause");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    engine.pause();
    let _ = render(&engine, 3.0);
    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), []);

    engine.resume();
    let out = take(&engine, CD as usize);
    let file = samples(&a);
    let _ = std::fs::remove_dir_all(dir);

    assert!(matches!(engine.switched()[..], [(_, CD)]));
    assert!(whole(&out, &file).is_some(), "faded in or cut");
}

#[test]
fn a_stop_while_waiting_drops_the_switch() {
    let dir = dir("rates-stop");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    engine.stop();
    let _ = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), [Event::Idle]);
}

#[test]
fn a_seek_while_waiting_moves_the_start() {
    let dir = dir("rates-seek");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    engine.seek(0.25);
    let out = take(&engine, CD as usize);
    let file = samples(&a);
    let _ = std::fs::remove_dir_all(dir);

    assert!(matches!(engine.switched()[..], [(_, CD)]));
    assert!(whole(&out, &file[CD as usize / 4..]).is_some(), "not there");
    assert!(whole(&out, &file).is_none(), "from the start");
}

#[test]
fn a_start_mid_song_begins_there_at_its_rate() {
    let dir = dir("rates-mid");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    let mid = Source {
        start_s: 0.25,
        ..Source::new("a", track(&a, "a"))
    };
    sing(&engine, vec![mid], 0.0);
    let out = take(&engine, CD as usize);
    let file = samples(&a);
    let _ = std::fs::remove_dir_all(dir);

    assert!(matches!(engine.switched()[..], [(_, CD)]));
    assert!(whole(&out, &file[CD as usize / 4..]).is_some(), "not there");
}

#[test]
fn another_scene_while_waiting_takes_over() {
    let dir = dir("rates-scene");
    let (a, b) = (song(&dir, "a", CD), song(&dir, "b", RATE));
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    solo(&engine, track(&b, "b"));
    let _ = render(&engine, 0.2);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), [started("b")]);
}

#[test]
fn a_short_fade_is_waited_for() {
    let dir = dir("rates-short");
    let a = tone_rated(&dir, "a", RATE * 4, RATE, A_HZ);
    let b = song(&dir, "b", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 0.2);
    single(&engine, track(&b, "b"), 0.2);
    let out = take(&engine, RATE as usize * 2);
    let file = samples(&b);
    let _ = std::fs::remove_dir_all(dir);

    let switched = engine.switched();
    let [(at, CD)] = switched[..] else {
        panic!("{switched:?}");
    };
    assert!(at > 0, "cut A off");
    // B glides in as the scene says, so only its end is the file's own.
    let tail = &file[file.len() / 2..];
    assert!(whole(&out[..at * 2], tail).is_none(), "B began before");
    assert!(peak(&out, at + 8192, 2048) > THERE, "B is silent");
}

#[test]
fn a_long_fade_converts_to_the_end_of_the_song() {
    let dir = dir("rates-long");
    let a = tone_rated(&dir, "a", RATE * 4, RATE, A_HZ);
    let b = song(&dir, "b", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 0.2);
    single(&engine, track(&b, "b"), 2.0);
    let _ = render(&engine, 0.1);
    assert_eq!(events(&engine), [started("a"), started("b")]);
    let _ = render(&engine, 3.0);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
}

#[test]
fn a_waiting_source_moved_behind_another_wishes_no_more() {
    let dir = dir("rates-behind");
    let a = song(&dir, "a", CD);
    let b = tone_rated(&dir, "b", RATE * 2, RATE, HZ);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    let behind = Source {
        begin: Begin::AfterEnd("b".into()),
        ..Source::new("a", track(&a, "a"))
    };
    sing(&engine, vec![Source::new("b", track(&b, "b")), behind], 0.0);
    let _ = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), [], "switched while B sounds");
    assert_eq!(events(&engine), [started("b")]);
}

#[test]
fn a_scene_emptied_while_its_source_waits_is_idle() {
    let dir = dir("rates-emptied");
    let a = song(&dir, "a", CD);
    let engine = following(RATE);

    solo(&engine, track(&a, "a"));
    engine.set(Scene {
        sources: Vec::new(),
        glide_s: 0.2,
    });
    let _ = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.switched(), []);
    assert_eq!(events(&engine), [Event::Idle]);
}
