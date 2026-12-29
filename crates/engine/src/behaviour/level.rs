//! A song's loudness correction changes while it plays: the song goes on, its level glides.

use super::*;

/// Seconds rendered before the correction changes, and after: enough for the glide.
const BEFORE_S: f64 = 1.0;
const AFTER_S: f64 = 1.0;

fn hear(engine: &Engine, seconds: f64) -> Vec<f32> {
    engine
        .render((seconds * f64::from(RATE)) as usize)
        .expect("offline")
}

/// How loud A is over the last fifth of a second of `out`.
fn level(out: &[f32]) -> f32 {
    let frames = RATE as usize / 5;
    heard(out, 2, A_HZ, out.len() / 2 - frames, frames)
}

/// The largest step between two frames of the left channel.
fn step(out: &[f32]) -> f32 {
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    left.windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

fn position(engine: &Engine) -> f64 {
    engine.status().position_s
}

/// The same scene, the sources named `id` corrected by `db`.
fn correct(engine: &Engine, sources: &mut [Source], id: &str, db: f32) {
    for source in sources.iter_mut().filter(|source| source.id == id) {
        source.track.gain_db = db;
    }
    sing(engine, sources.to_vec(), 0.0);
}

#[test]
fn another_correction_goes_on_with_the_song_and_glides_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    for (from, to) in [(0.0, -6.0), (0.0, 9.0), (-6.0, 0.0), (6.0, -24.0)] {
        let engine = engine();
        let mut start = track(&a, "a");
        start.gain_db = from;
        let mut sources = solo(&engine, start);
        let before = level(&hear(&engine, BEFORE_S));
        let at = position(&engine);

        correct(&engine, &mut sources, "a", to);
        let out = hear(&engine, AFTER_S);

        let went = position(&engine) - at;
        assert!((went - AFTER_S).abs() < 0.05, "{from} to {to}: {went}");
        let wanted = before * klang_dsp::db(to - from);
        let after = level(&out);
        assert!(
            (after / wanted - 1.0).abs() < 0.05,
            "{from} to {to}: {after}"
        );
        let loudest = klang_dsp::db(from.max(to).max(0.0));
        assert!(step(&out) < MAX_STEP * loudest, "{from} to {to}: a click");
        assert!(heard(&out, 2, A_HZ, 0, WINDOW) > THERE * 0.5, "a hole");
    }
}

#[test]
fn a_mix_goes_on_through_another_correction() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let b = tone_at(dir.path(), "b", 6, B_HZ);
    let engine = engine();
    let mut sources = solo(&engine, track(&a, "a"));
    follow(&engine, &mut sources, track(&b, "b"), Join::Crossfade(2.0));
    let out = hear(&engine, 3.0);
    assert!(heard(&out, 2, B_HZ, out.len() / 2 - WINDOW, WINDOW) > THERE);
    let mixing = engine.status().mixing.expect("mixing");

    correct(&engine, &mut sources, "a", -6.0);
    correct(&engine, &mut sources, "b", -6.0);
    let out = hear(&engine, 0.5);

    let on = engine.status().mixing.expect("still mixing");
    assert!(on > mixing, "the mix began anew: {mixing} to {on}");
    assert!(step(&out) < 2.0 * MAX_STEP, "a click");
    let out = hear(&engine, 3.0);
    let b_after = heard(&out, 2, B_HZ, out.len() / 2 - WHOLE, WHOLE);
    assert!(
        (b_after / (0.25 * klang_dsp::db(-6.0)) - 1.0).abs() < 0.1,
        "{b_after}"
    );
}

#[test]
fn a_waiting_song_begins_at_its_new_correction() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    let engine = engine();
    let mut sources = solo(&engine, track(&a, "a"));
    follow(&engine, &mut sources, track(&b, "b"), Join::Gapless);
    let _ = hear(&engine, 0.5);
    events(&engine);

    correct(&engine, &mut sources, "b", -12.0);
    let out = hear(&engine, 2.0);

    let from = (1.6 * f64::from(RATE)) as usize;
    let first = heard(&out, 2, B_HZ, from, WHOLE);
    assert!(
        (first / (0.25 * klang_dsp::db(-12.0)) - 1.0).abs() < 0.1,
        "{first}"
    );
    let started = events(&engine);
    assert_eq!(
        started
            .iter()
            .filter(|event| matches!(event, Event::Started { .. }))
            .count(),
        1
    );
}

#[test]
fn a_voice_is_corrected_among_others_unheard_or_not() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let b = tone_at(dir.path(), "b", 4, B_HZ);
    let engine = engine();
    // `a` is silent: virtual, only its time runs.
    let mut voices = vec![voice(&a, "a", 1.0), voice(&b, "b", 1.0)];
    sing(&engine, voices.clone(), 0.0);
    let _ = hear(&engine, 0.5);
    voices[0].gain = 0.0;
    sing(&engine, voices.clone(), 0.0);
    let _ = hear(&engine, 0.5);

    correct(&engine, &mut voices, "a", -12.0);
    let _ = hear(&engine, 0.5);
    voices[0].gain = 1.0;
    sing(&engine, voices.clone(), 0.0);
    let out = hear(&engine, 1.0);

    let a_after = level(&out);
    assert!(
        (a_after / (0.25 * klang_dsp::db(-12.0)) - 1.0).abs() < 0.1,
        "{a_after}"
    );
}

#[test]
fn another_tempo_goes_on_through_another_correction() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 8, A_HZ);
    let engine = engine();
    engine.set_tempo(1.5);
    let mut sources = solo(&engine, track(&a, "a"));
    let _ = hear(&engine, BEFORE_S);
    let at = position(&engine);

    correct(&engine, &mut sources, "a", -6.0);
    let out = hear(&engine, AFTER_S);

    let went = position(&engine) - at;
    assert!((went - 1.5 * AFTER_S).abs() < 0.1, "{went}");
    assert!(step(&out) < MAX_STEP, "a click");
}

#[test]
fn a_finished_download_named_without_its_handle_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    download.finish();
    let engine = engine();
    let mut sources = solo(&engine, download.track());
    let _ = hear(&engine, BEFORE_S);
    let at = position(&engine);

    sources[0].track.growing = None;
    sing(&engine, sources, 0.0);
    let _ = hear(&engine, AFTER_S);

    let went = position(&engine) - at;
    assert!((went - AFTER_S).abs() < 0.05, "{went}");
}

/// Each sound setting changed while a tone plays, one on top of those before: the song
/// goes on, without a hole and without a step beyond the tone's own.
#[test]
fn no_sound_setting_stops_cuts_or_clicks() {
    use klang_dsp::settings::{Band, Crossfeed, FilterKind};
    use klang_dsp::{DspSettings, Hearing, Layout};
    type Change = (&'static str, fn(&mut DspSettings));
    const CHANGES: &[Change] = &[
        ("preamp", |s| s.preamp_db = -6.0),
        ("eq", |s| {
            s.eq.enabled = true;
            s.eq.bands = vec![Band {
                kind: FilterKind::Peak,
                hz: A_HZ,
                gain_db: -6.0,
                q: 1.0,
            }];
        }),
        ("eq off", |s| s.eq.enabled = false),
        ("compressor", |s| s.compressor.enabled = true),
        ("compressor off", |s| s.compressor.enabled = false),
        ("width", |s| s.width = 1.6),
        ("crossfeed", |s| s.crossfeed = Crossfeed::Strong),
        ("crossfeed off", |s| s.crossfeed = Crossfeed::Off),
        ("hearing", |s| s.hearing = Hearing::Headphones),
        ("upmix", |s| s.upmix.layout = Layout::Surround51),
        ("limiter off", |s| s.limiter.enabled = false),
        ("limiter on", |s| s.limiter.enabled = true),
    ];

    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 20, A_HZ);
    let engine = engine();
    solo(&engine, track(&a, "a"));
    let mut last = hear(&engine, BEFORE_S);
    let mut settings = DspSettings::default();
    let mut wrong = Vec::new();

    let mut changes: Vec<Option<&Change>> = CHANGES.iter().map(Some).collect();
    changes.push(None);
    for change in changes {
        let at = position(&engine);
        let name = match change {
            Some((name, change)) => {
                change(&mut settings);
                engine.set_dsp(&settings);
                name
            }
            None => {
                engine.set_volume(0.3);
                "volume"
            }
        };
        let out = hear(&engine, 0.5);
        let went = position(&engine) - at;

        let mut joined = last[last.len() - 2..].to_vec();
        joined.extend_from_slice(&out);
        let largest = step(&joined);
        let frames = out.len() / 2;
        let quietest = (0..frames / WINDOW)
            .map(|window| heard(&out, 2, A_HZ, window * WINDOW, WINDOW))
            .fold(f32::MAX, f32::min);

        if (went - 0.5).abs() > 0.05 {
            wrong.push(format!("{name}: {went} s"));
        }
        if largest > MAX_STEP || quietest < THERE * 0.5 {
            wrong.push(format!("{name}: step {largest}, quietest {quietest}"));
        }
        last = out;
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
