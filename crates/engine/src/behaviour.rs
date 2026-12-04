//! What the engine does, heard offline: each track a tone of its own pitch, the rendered
//! output measured per pitch. No device, no timing: the same result on every run.

use std::path::Path;

use klang_dsp::Plan;

use crate::testwav::{RATE, heard, tone_at};
use crate::{Begin, Config, Ending, Engine, Event, Ramp, Scene, Side, Source, Track};

const A_HZ: f32 = 440.0;
const B_HZ: f32 = 660.0;
/// Frames one level reading spans: about 21 ms.
const WINDOW: usize = 1024;
/// A pitch counts as there above this amplitude (a full tone reads about 0.25).
const THERE: f32 = 0.05;
/// Frames an onset reading spans: 22 periods of A and 33 of B exactly, so neither leaks
/// into the other's reading.
const WHOLE: usize = 2400;
/// Frames the onset search moves by.
const STEP: usize = 32;

fn engine() -> Engine {
    let config = Config {
        volume: 1.0,
        ..Config::default()
    };
    Engine::offline(config, RATE)
}

fn track(path: &Path, id: &str) -> Track {
    Track {
        id: id.into(),
        path: path.into(),
        gain_db: 0.0,
        length_s: None,
    }
}

/// How a track follows the one before it.
// Test code: one value per call, a box would only add noise.
#[allow(clippy::large_enum_variant)]
enum Join {
    /// Starts the moment the one before ends.
    Gapless,
    /// Equal-power crossfade of this many seconds, ending with the one before.
    Crossfade(f64),
    /// Crossfade of this many seconds, starting at once.
    Now(f64),
    /// A full plan.
    Plan(Plan),
}

/// A looping source at a level, as one of several voices.
fn voice(path: &Path, id: &str, gain: f32) -> Source {
    Source {
        gain,
        ending: Ending::Loop,
        ..Source::new(id, track(path, id))
    }
}

fn sing(engine: &Engine, voices: Vec<Source>, fade_s: f32) {
    engine.set(Scene {
        sources: voices,
        glide_s: fade_s,
    });
}

/// `track` alone, now; what sounded stays only as it fades out over `fade_s`.
fn single(engine: &Engine, track: Track, fade_s: f32) -> Vec<Source> {
    let sources = vec![Source::new(&track.id.clone(), track)];
    sing(engine, sources.clone(), fade_s);
    sources
}

/// `track` alone, now, cut.
fn solo(engine: &Engine, track: Track) -> Vec<Source> {
    single(engine, track, 0.0)
}

/// `track` after the last source of `lineup`, as `join` says. What sounds stays; only
/// the last one learns how it leads out, its own mix in going on.
fn follow(engine: &Engine, lineup: &mut Vec<Source>, track: Track, join: Join) {
    let lead = lineup.last().map(|source| source.id.clone());
    let id = track.id.clone();
    let (begin, plan, start_s) = match (&join, lead.clone()) {
        (_, None) => (Begin::Now, None, 0.0),
        (Join::Gapless, Some(lead)) => (Begin::AfterEnd(lead), None, 0.0),
        (Join::Crossfade(seconds), Some(lead)) => (
            Begin::BeforeEnd {
                source: lead,
                seconds: *seconds,
            },
            Some(Plan::crossfade(*seconds, *seconds)),
            0.0,
        ),
        (Join::Now(seconds), Some(_)) => {
            (Begin::Now, Some(Plan::crossfade(*seconds, *seconds)), 0.0)
        }
        (Join::Plan(plan), Some(lead)) => (
            Begin::At {
                source: lead,
                at_s: plan.start,
            },
            Some(plan.clone()),
            plan.entry,
        ),
    };
    let ramp = |side| {
        plan.clone().map(|plan| Ramp {
            plan,
            side,
            clock: id.clone(),
        })
    };

    if let Some(lead) = lineup.last_mut() {
        lead.ramps.retain(|ramp| ramp.side == Side::Incoming);
        lead.ramps.extend(ramp(Side::Outgoing));
    }
    lineup.push(Source {
        start_s,
        begin,
        ramps: ramp(Side::Incoming).into_iter().collect(),
        ..Source::new(&id, track)
    });
    engine.set(Scene {
        sources: lineup.clone(),
        glide_s: 0.0,
    });
}

/// `seconds` of an offline engine's output.
fn render(engine: &Engine, seconds: f64) -> Vec<f32> {
    engine
        .render(frames(seconds))
        .expect("an offline engine renders")
}

fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize
}

/// The amplitude of `hz` in a window starting at `seconds`.
fn at(out: &[f32], hz: f32, seconds: f64) -> f32 {
    heard(out, 2, hz, frames(seconds), WINDOW)
}

/// The first window start from which `hz` is there, searched from `from`. The window
/// shifts every onset alike, so differences between onsets are exact to `STEP`.
fn onset(out: &[f32], hz: f32, from: usize) -> Option<usize> {
    let last = (out.len() / 2).saturating_sub(WHOLE);
    (from..last)
        .step_by(STEP)
        .find(|&frame| heard(out, 2, hz, frame, WHOLE) > THERE)
}

/// The loudest sample of the left channel in `frames` frames from `from`.
fn peak(out: &[f32], from: usize, frames: usize) -> f32 {
    out[from * 2..(from + frames) * 2]
        .iter()
        .step_by(2)
        .fold(0.0, |peak: f32, sample| peak.max(sample.abs()))
}

fn events(engine: &Engine) -> Vec<Event> {
    engine.events().try_iter().collect()
}

#[test]
fn a_played_track_is_heard_and_reported() {
    let dir = crate::testwav::dir("heard");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    assert!(at(&out, A_HZ, 0.2) > THERE, "silence");
    // A neighbouring pitch leaks a little into the reading; far below a real tone.
    assert!(
        at(&out, B_HZ, 0.2) < THERE / 2.0,
        "a pitch that is not there"
    );
    assert_eq!(events(&engine), vec![Event::Started { id: "a".into() }]);
}

#[test]
fn a_gapless_track_follows_the_last_frame() {
    let dir = crate::testwav::dir("gapless");
    let a = tone_at(&dir, "a", 1, A_HZ);
    let b = tone_at(&dir, "b", 2, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let out = render(&engine, 1.5);
    let _ = std::fs::remove_dir_all(dir);

    // No stretch of `STEP` frames without sound from the first one to well after A's end.
    let first = out
        .chunks(2)
        .position(|frame| frame[0] != 0.0)
        .expect("silence");
    let gap = (first..frames(1.4))
        .step_by(STEP)
        .find(|&frame| peak(&out, frame, STEP) < THERE * 2.0);
    assert_eq!(gap, None, "a gap at frame {gap:?}");
    assert!(at(&out, A_HZ, 1.2) < THERE, "A plays on");
    assert!(at(&out, B_HZ, 1.2) > THERE, "B never came");
}

#[test]
fn a_crossfade_takes_one_down_while_the_other_comes_up() {
    let dir = crate::testwav::dir("crossfade");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(1.0));
    let out = render(&engine, 3.5);
    let _ = std::fs::remove_dir_all(dir);

    let full = at(&out, A_HZ, 1.0);
    assert!(at(&out, B_HZ, 1.0) < THERE, "B before the fade");
    // Halfway, equal power: both near 0.7 of full.
    let (half_a, half_b) = (at(&out, A_HZ, 2.5), at(&out, B_HZ, 2.5));
    assert!(
        (half_a / full - 0.7).abs() < 0.15,
        "A halfway at {}",
        half_a / full
    );
    assert!(
        (half_b / full - 0.7).abs() < 0.15,
        "B halfway at {}",
        half_b / full
    );
    assert!(at(&out, A_HZ, 3.2) < THERE, "A after the fade");
    assert!(at(&out, B_HZ, 3.2) / full > 0.9, "B after the fade");
}

/// Where B is first heard when a plan names `start` seconds into A.
fn plan_onset(start: f64) -> (usize, Vec<Event>) {
    let dir = crate::testwav::dir(&format!("plan-{start}"));
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    let mut plan = Plan::crossfade(3.0, 0.5);
    plan.start = start;
    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Plan(plan));
    let out = render(&engine, 2.5);
    let _ = std::fs::remove_dir_all(dir);
    (
        onset(&out, B_HZ, 0).expect("B never entered"),
        events(&engine),
    )
}

/// Where B is first heard when it fades in the same way from the very first frame.
fn now_onset() -> usize {
    let dir = crate::testwav::dir("plan-now");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Now(0.5));
    let out = render(&engine, 1.0);
    let _ = std::fs::remove_dir_all(dir);
    onset(&out, B_HZ, 0).expect("B never entered")
}

#[test]
fn a_plan_starts_on_the_frame_it_names() {
    // Moving the plan by 360 frames moves B by exactly that. Started at block edges
    // instead, both would start on the same edge (60 000 and 60 360 lie in one block).
    let (early, seen) = plan_onset(1.25);
    // Measured alike, B under the plan comes exactly 1.25 s after B from the start.
    let late_by = (early as i64 - (now_onset() + frames(1.25)) as i64).unsigned_abs();
    assert!(
        late_by as usize <= STEP,
        "B entered {late_by} frames off 1.25 s"
    );
    let (late, _) = plan_onset(1.2575);
    let moved = late as i64 - early as i64;
    assert!(
        (moved - frames(0.0075) as i64).unsigned_abs() as usize <= STEP,
        "B moved {moved} frames for 360"
    );

    let mixing: Vec<_> = seen
        .into_iter()
        .filter(|event| matches!(event, Event::Mixing { .. }))
        .collect();
    assert_eq!(
        mixing,
        vec![Event::Mixing {
            from: "a".into(),
            to: "b".into()
        }]
    );
}

#[test]
fn voices_glide_to_their_levels() {
    let dir = crate::testwav::dir("voices");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0), voice(&b, "b", 0.5)], 0.1);
    let out = render(&engine, 1.0);
    let _ = std::fs::remove_dir_all(dir);

    let ratio = at(&out, B_HZ, 0.8) / at(&out, A_HZ, 0.8);
    assert!((ratio - 0.5).abs() < 0.05, "B to A at {ratio}");
    let levels = engine.status().voices;
    assert_eq!(levels.len(), 2, "{levels:?}");
}

#[test]
fn a_pause_fades_out_and_a_resume_fades_back() {
    let dir = crate::testwav::dir("pause");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let before = render(&engine, 0.5);
    engine.pause();
    let paused = render(&engine, 0.2);
    engine.resume();
    let after = render(&engine, 0.3);
    let _ = std::fs::remove_dir_all(dir);

    // The ramp lasts 20 ms: four steps of 5 ms, each quieter (or louder), none a cut.
    let ramp = |out: &[f32]| -> Vec<f32> {
        (0..4)
            .map(|step| peak(out, step * frames(0.005), frames(0.005)))
            .collect()
    };
    let down = ramp(&paused);
    assert!(
        down.windows(2).all(|w| w[1] < w[0]),
        "no fade out: {down:?}"
    );
    assert!(down[3] > 0.0, "cut to silence: {down:?}");
    let tail = &paused[frames(0.05) * 2..];
    assert!(tail.iter().all(|s| *s == 0.0), "sound while paused");

    let up = ramp(&after);
    assert!(up.windows(2).all(|w| w[1] > w[0]), "no fade in: {up:?}");
    let full = at(&before, A_HZ, 0.3);
    assert!(at(&after, A_HZ, 0.1) / full > 0.9, "quieter after resume");
    assert!(!engine.status().paused);
}

#[test]
fn a_seek_moves_where_the_track_plays() {
    let dir = crate::testwav::dir("seek");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 0.2);
    engine.seek(2.0);
    let _ = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let position = engine.status().position_s;
    assert!((position - 2.1).abs() < 0.03, "at {position}");
}

#[test]
fn a_track_that_will_not_play_is_reported_and_idle_follows() {
    let dir = crate::testwav::dir("unplayable");
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    solo(&engine, track(&broken, "x"));
    let _ = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let seen = events(&engine);
    assert!(
        seen.iter()
            .any(|event| matches!(event, Event::Failed { id, .. } if id == "x")),
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&Event::Idle));
}

/// The amplitude of `hz` read over `WHOLE` frames from `seconds`.
fn clean(out: &[f32], hz: f32, seconds: f64) -> f32 {
    heard(out, 2, hz, frames(seconds), WHOLE)
}

fn heard_ids(engine: &Engine) -> Vec<String> {
    engine
        .status()
        .voices
        .into_iter()
        .map(|(id, ..)| id)
        .collect()
}

#[test]
fn a_voice_left_out_fades_instead_of_breaking_off() {
    let dir = crate::testwav::dir("leftout");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    sing(
        &engine,
        vec![voice(&a, "a", 1.0), voice(&b, "b", 1.0)],
        0.05,
    );
    let before = render(&engine, 0.5);
    sing(&engine, vec![voice(&a, "a", 1.0)], 1.0);
    let fading = render(&engine, 0.2);
    // Gone below 1e-4: about three times the glide.
    let after = render(&engine, 3.5);
    let _ = std::fs::remove_dir_all(dir);

    let full = clean(&before, B_HZ, 0.4);
    let mid = clean(&fading, B_HZ, 0.0);
    assert!(
        mid > full * 0.3 && mid < full * 0.95,
        "B at {mid} of {full}"
    );
    assert!(clean(&after, B_HZ, 3.4) < THERE / 2.0, "B never left");
    assert_eq!(heard_ids(&engine), vec!["a".to_string()]);
    assert!(clean(&after, A_HZ, 3.4) > THERE, "A stopped");
}

#[test]
fn a_new_voice_at_silence_opens_nothing() {
    let dir = crate::testwav::dir("silentvoice");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let b = tone_at(&dir, "b", 2, B_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0), voice(&b, "b", 0.0)], 0.1);
    let _ = render(&engine, 0.2);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(heard_ids(&engine), vec!["a".to_string()]);
}

#[test]
fn a_broken_voice_is_reported_and_the_others_sing_on() {
    let dir = crate::testwav::dir("brokenvoice");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    sing(
        &engine,
        vec![voice(&a, "a", 1.0), voice(&broken, "x", 1.0)],
        0.05,
    );
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    let seen = events(&engine);
    let failed = seen
        .iter()
        .filter(|event| matches!(event, Event::Failed { id, .. } if id == "x"))
        .count();
    assert_eq!(failed, 1, "{seen:?}");
    assert!(!seen.contains(&Event::Idle), "{seen:?}");
    assert!(clean(&out, A_HZ, 0.3) > THERE, "A stopped");
}

#[test]
fn a_playing_track_sings_on_as_a_voice() {
    let dir = crate::testwav::dir("takeover");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.0);
    sing(&engine, vec![voice(&a, "a", 1.0)], 0.5);
    let _ = render(&engine, 0.2);
    let _ = std::fs::remove_dir_all(dir);

    // Not started over: it goes on from where it was.
    let position = engine.status().position_s;
    assert!(position > 1.1, "restarted: at {position}");
}

#[test]
fn a_track_after_the_voices_comes_in_as_they_fade() {
    let dir = crate::testwav::dir("toone");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0)], 0.05);
    let before = render(&engine, 0.5);
    let _ = events(&engine);
    single(&engine, track(&b, "b"), 1.0);
    let during = render(&engine, 0.3);
    let after = render(&engine, 1.5);
    let _ = std::fs::remove_dir_all(dir);

    let full = clean(&before, A_HZ, 0.4);
    assert!(clean(&during, A_HZ, 0.0) > full * 0.3, "A cut off");
    assert!(clean(&during, B_HZ, 0.2) > THERE, "B not coming");
    assert!(clean(&after, A_HZ, 1.4) < THERE / 2.0, "A never left");
    assert!(clean(&after, B_HZ, 1.4) / full > 0.9, "B not full");
    assert!(events(&engine).contains(&Event::Started { id: "b".into() }));
}

#[test]
fn one_track_plays_twice_in_one_scene() {
    let dir = crate::testwav::dir("twice");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    let first = crate::Source::new("first", track(&a, "a"));
    let second = crate::Source {
        start_s: 1.0,
        ..crate::Source::new("second", track(&a, "a"))
    };
    engine.set(crate::Scene {
        sources: vec![first, second],
        glide_s: 0.0,
    });
    let _ = render(&engine, 0.2);
    let _ = std::fs::remove_dir_all(dir);

    let started: Vec<Event> = events(&engine);
    assert!(started.contains(&Event::Started { id: "first".into() }));
    assert!(started.contains(&Event::Started {
        id: "second".into()
    }));
}

mod handover;
mod place;
mod scale;
