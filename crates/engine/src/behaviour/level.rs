//! A song's loudness correction changes while it plays: the song goes on, its level glides.

use klang_dsp::settings::{Band, Crossfeed, FilterKind, UpmixMethod};
use klang_dsp::{DspSettings, Hearing, Layout, Place, Position};

use super::*;
use crate::testwav::tone_apart;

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

    // `b` begins 1.5 s from here; read once `a`'s last frames are out of the chain.
    let from = frames(1.51);
    let loudest = out[from * 2..(from + frames(0.01)) * 2]
        .iter()
        .fold(0.0f32, |peak, x| peak.max(x.abs()));
    let wanted = 0.25 * klang_dsp::db(-12.0);
    assert!((loudest / wanted - 1.0).abs() < 0.1, "begins at {loudest}");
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
    correct(&engine, &mut voices, "b", -12.0);
    let out = hear(&engine, 0.5);
    let wanted = 0.25 * klang_dsp::db(-12.0);
    let early = heard(&out, 2, B_HZ, 0, WHOLE);
    assert!(early > wanted * 1.3, "`b` jumped: {early}");
    let settled = heard(&out, 2, B_HZ, out.len() / 2 - WHOLE, WHOLE);
    assert!((settled / wanted - 1.0).abs() < 0.1, "`b`: {settled}");

    voices[0].gain = 1.0;
    sing(&engine, voices.clone(), 0.0);
    let out = hear(&engine, 1.0);

    // Never louder than its new level, from the first window it is heard in.
    let loudest = (0..out.len() / 2 - WHOLE)
        .step_by(STEP)
        .map(|from| heard(&out, 2, A_HZ, from, WHOLE))
        .fold(0.0f32, f32::max);
    assert!((loudest / wanted - 1.0).abs() < 0.1, "`a`: {loudest}");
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

type Change = (&'static str, fn(&mut DspSettings));

/// The least a level moves when a setting does something; unchanged ones read below 0.0003.
const CHANGED: f32 = 0.001;

/// The settings the changes start from: only the matrix upmix gives tones a centre and
/// surrounds to change.
fn first_settings() -> DspSettings {
    let mut settings = DspSettings::default();
    settings.upmix.method = UpmixMethod::Matrix;
    settings
}

/// Each on top of those before. `upmix.layout` is not one: the engine upmixes to its
/// output's layout.
const CHANGES: &[Change] = &[
    ("preamp", |s| s.preamp_db = -12.0),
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
    // Before what only headphones have.
    ("hearing", |s| s.hearing = Hearing::Headphones),
    ("curve", |s| {
        s.headphone_curve.filters.enabled = true;
        s.headphone_curve.filters.bands = vec![Band {
            kind: FilterKind::Peak,
            hz: A_HZ,
            gain_db: -6.0,
            q: 1.0,
        }];
    }),
    ("curve off", |s| s.headphone_curve.filters.enabled = false),
    ("crossfeed", |s| s.crossfeed = Crossfeed::Strong),
    ("crossfeed off", |s| s.crossfeed = Crossfeed::Off),
    ("upmix centre", |s| s.upmix.center = 0.1),
    ("upmix surrounds", |s| s.upmix.surround_db = -12.0),
    ("preamp up", |s| s.preamp_db = 6.0),
    ("limiter off", |s| s.limiter.enabled = false),
    ("limiter on", |s| s.limiter.enabled = true),
];

/// Left and right of the song, and the voice at a place.
const PITCHES: [f32; 4] = [A_HZ, B_HZ, C_HZ, D_HZ];
const C_HZ: f32 = 880.0;
const D_HZ: f32 = 320.0;
const CHANNELS: usize = 6;
/// Seconds after each change, and the last of them read as settled.
const EACH_S: f64 = 0.5;
const SETTLED_S: f64 = 0.2;

/// How loud each pitch is in each channel over the last `SETTLED_S` of `out`.
fn levels(out: &[f32]) -> Vec<f32> {
    let from = out.len() / CHANNELS - frames(SETTLED_S);
    (0..CHANNELS)
        .flat_map(|channel| {
            PITCHES.map(|hz| heard(&out[channel..], CHANNELS, hz, from, frames(SETTLED_S)))
        })
        .collect()
}

/// The largest step between two frames of any channel.
fn largest_step(out: &[f32]) -> f32 {
    out.iter()
        .zip(out.iter().skip(CHANNELS))
        .map(|(a, b)| (b - a).abs())
        .fold(0.0, f32::max)
}

/// The quietest 21 ms of the loudest channel: a hole shows here.
fn quietest(out: &[f32]) -> f32 {
    out.as_chunks::<{ WINDOW * CHANNELS }>()
        .0
        .iter()
        .map(|window| window.iter().fold(0.0f32, |peak, x| peak.max(x.abs())))
        .fold(f32::MAX, f32::min)
}

/// A song with its own tone on each side, loud enough for the limiter, and a voice to the
/// right, in 5.1.
fn everything(dir: &Path) -> Engine {
    let config = Config {
        volume: 1.0,
        layout: Layout::Surround51,
        dsp: first_settings(),
        ..Config::default()
    };
    let engine = Engine::offline(config, RATE);
    let song = tone_apart(dir, "song", 20, A_HZ, B_HZ, D_HZ);
    let voice = tone_at(dir, "voice", 20, C_HZ);
    let mut loud = track(&song, "song");
    loud.gain_db = 9.0;
    let placed = Source {
        place: Place::At(Position {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Source::new("voice", track(&voice, "voice"))
    };
    sing(&engine, vec![Source::new("song", loud), placed], 0.0);
    engine
}

/// Each sound setting changed while music plays: it changes what is heard, the song goes
/// on, without a hole and without a step beyond the signal's own before or after.
#[test]
fn no_sound_setting_stops_cuts_or_clicks() {
    let dir = tempfile::tempdir().unwrap();
    let engine = everything(dir.path());
    let mut last = hear_all(&engine, BEFORE_S);
    let mut settings = first_settings();
    let mut wrong = Vec::new();

    let steps = CHANGES.iter().map(Some).chain([None]);
    for change in steps {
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
        let out = hear_all(&engine, EACH_S);
        wrong.extend(judge(name, &last, &out, position(&engine) - at));
        last = out;
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn hear_all(engine: &Engine, seconds: f64) -> Vec<f32> {
    engine.render(frames(seconds)).expect("offline")
}

/// What is wrong with the step from `last` to `out`.
fn judge(name: &str, last: &[f32], out: &[f32], went: f64) -> Vec<String> {
    let mut wrong = Vec::new();
    let moved = levels(last)
        .iter()
        .zip(levels(out))
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    if moved < CHANGED {
        wrong.push(format!("{name}: changes nothing ({moved})"));
    }
    if (went - EACH_S).abs() > 0.05 {
        wrong.push(format!("{name}: {went} s"));
    }

    let mut joined = last[last.len() - CHANNELS..].to_vec();
    joined.extend_from_slice(out);
    let own = largest_step(&last[last.len() / 2..]).max(largest_step(&out[out.len() / 2..]));
    let largest = largest_step(&joined);
    if largest > own * 1.2 {
        wrong.push(format!(
            "{name}: a step of {largest}, the signal's own {own}"
        ));
    }
    let floor = quietest(&last[last.len() / 2..]).min(quietest(&out[out.len() / 2..]));
    let low = quietest(out);
    if low < floor * 0.7 {
        wrong.push(format!("{name}: down to {low}, settled at least {floor}"));
    }
    wrong
}
