//! What the engine does, heard offline: each track a tone of its own pitch, the rendered
//! output measured per pitch. No device, no timing: the same result on every run.

use std::path::Path;

use klang_dsp::Plan;

use crate::testwav::{RATE, heard, tone_at, tone_from, tone_then_silence};
use crate::{Begin, Config, Ending, Engine, Event, Growing, Ramp, Scene, Side, Source, Track};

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
/// The largest step between two frames a full-volume tone has, with room (about 0.0144).
const MAX_STEP: f32 = 0.02;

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
        growing: None,
        stream: None,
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
        hurry: None,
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
        hurry: None,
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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let out = render(&engine, 0.5);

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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let out = render(&engine, 1.5);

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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(1.0));
    let out = render(&engine, 3.5);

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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    let mut plan = Plan::crossfade(3.0, 0.5);
    plan.start = start;
    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Plan(plan));
    let out = render(&engine, 2.5);
    (
        onset(&out, B_HZ, 0).expect("B never entered"),
        events(&engine),
    )
}

/// Where B is first heard when it fades in the same way from the very first frame.
fn now_onset() -> usize {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Now(0.5));
    let out = render(&engine, 1.0);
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
    assert!(
        matches!(&mixing[..], [Event::Mixing { from, to, .. }] if from == "a" && to == "b"),
        "{mixing:?}"
    );
}

/// The second of the song going out that `Mixing` names is where the next one is heard to
/// come in: on time, and with the moment already past as it is set.
#[test]
fn a_mix_names_the_second_it_began_at() {
    // A fade of half a second is heard some 60 ms after it begins.
    const FADE_S: f64 = 0.5;
    const NEAR_S: f64 = 0.12;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    // Seconds of A played before B is set, and where the mix then begins.
    for (before, begins) in [(0.0, 3.0 - FADE_S), (2.75, 2.75)] {
        let engine = engine();
        let mut lineup = solo(&engine, track(&a, "a"));
        let mut out = render(&engine, before);

        follow(
            &engine,
            &mut lineup,
            track(&b, "b"),
            Join::Crossfade(FADE_S),
        );
        out.extend(render(&engine, 3.5));

        let named = events(&engine).into_iter().find_map(|event| match event {
            Event::Mixing { from_s, .. } => Some(from_s),
            _ => None,
        });
        let named = named.expect("a mix");
        let heard = onset(&out, B_HZ, 0).expect("B never entered") as f64 / f64::from(RATE);
        assert!((named - begins).abs() < 0.02, "named {named}, not {begins}");
        assert!(
            (heard - named).abs() < NEAR_S,
            "heard at {heard}, named {named}"
        );
    }
}

#[test]
fn voices_glide_to_their_levels() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0), voice(&b, "b", 0.5)], 0.1);
    let out = render(&engine, 1.0);

    let ratio = at(&out, B_HZ, 0.8) / at(&out, A_HZ, 0.8);
    assert!((ratio - 0.5).abs() < 0.05, "B to A at {ratio}");
    let levels = engine.status().voices;
    assert_eq!(levels.len(), 2, "{levels:?}");
}

#[test]
fn a_pause_fades_out_and_a_resume_fades_back() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let before = render(&engine, 0.5);
    engine.pause();
    let paused = render(&engine, 0.2);
    engine.resume();
    let after = render(&engine, 0.3);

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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 0.2);
    engine.seek(2.0);
    let _ = render(&engine, 0.1);

    let position = engine.status().position_s;
    assert!((position - 2.1).abs() < 0.03, "at {position}");
}

#[test]
fn a_track_that_will_not_play_is_reported_and_idle_follows() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    solo(&engine, track(&broken, "x"));
    let _ = render(&engine, 0.1);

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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0), voice(&b, "b", 0.0)], 0.1);
    let _ = render(&engine, 0.2);

    assert_eq!(heard_ids(&engine), vec!["a".to_string()]);
}

#[test]
fn a_broken_voice_is_reported_and_the_others_sing_on() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let broken = dir.path().join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    sing(
        &engine,
        vec![voice(&a, "a", 1.0), voice(&broken, "x", 1.0)],
        0.05,
    );
    let out = render(&engine, 0.5);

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
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.0);
    sing(&engine, vec![voice(&a, "a", 1.0)], 0.5);
    let _ = render(&engine, 0.2);

    // Not started over: it goes on from where it was.
    let position = engine.status().position_s;
    assert!(position > 1.1, "restarted: at {position}");
}

#[test]
fn a_track_after_the_voices_comes_in_as_they_fade() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0)], 0.05);
    let before = render(&engine, 0.5);
    let _ = events(&engine);
    single(&engine, track(&b, "b"), 1.0);
    let during = render(&engine, 0.3);
    let after = render(&engine, 1.5);

    let full = clean(&before, A_HZ, 0.4);
    assert!(clean(&during, A_HZ, 0.0) > full * 0.3, "A cut off");
    assert!(clean(&during, B_HZ, 0.2) > THERE, "B not coming");
    assert!(clean(&after, A_HZ, 1.4) < THERE / 2.0, "A never left");
    assert!(clean(&after, B_HZ, 1.4) / full > 0.9, "B not full");
    assert!(events(&engine).contains(&Event::Started { id: "b".into() }));
}

#[test]
fn one_track_plays_twice_in_one_scene() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let engine = engine();

    let first = crate::Source::new("first", track(&a, "a"));
    let second = crate::Source {
        start_s: 1.0,
        ..crate::Source::new("second", track(&a, "a"))
    };
    engine.set(crate::Scene {
        sources: vec![first, second],
        glide_s: 0.0,
        hurry: None,
    });
    let _ = render(&engine, 0.2);

    let started: Vec<Event> = events(&engine);
    assert!(started.contains(&Event::Started { id: "first".into() }));
    assert!(started.contains(&Event::Started {
        id: "second".into()
    }));
}

/// Seconds of tone in a growing file: long enough that the decoder's lead of about 1 MiB
/// leaves a good part to play.
const GROWING_S: u32 = 20;

/// A file that is written in pieces: its finished bytes, the path being filled, and the
/// handle the engine watches.
struct Download {
    whole: Vec<u8>,
    path: std::path::PathBuf,
    growing: Growing,
}

impl Download {
    fn new(dir: &Path) -> Download {
        Download::with_junk(dir, 0)
    }

    /// A file whose header holds `junk` bytes of an unknown chunk before the audio, like
    /// the cover art in a tag.
    fn with_junk(dir: &Path, junk: usize) -> Download {
        const DATA_AT: usize = 36;
        let mut whole = std::fs::read(tone_at(dir, "whole", GROWING_S, A_HZ)).unwrap();
        if junk > 0 {
            let mut chunk = b"JUNK".to_vec();
            chunk.extend_from_slice(&(junk as u32).to_le_bytes());
            chunk.resize(8 + junk, 0);
            whole.splice(DATA_AT..DATA_AT, chunk);
            let riff = (whole.len() - 8) as u32;
            whole[4..8].copy_from_slice(&riff.to_le_bytes());
        }
        let path = dir.join("growing.wav");
        std::fs::write(&path, b"").unwrap();
        Download {
            whole,
            path,
            growing: Growing::new(),
        }
    }

    /// The file holds its first `bytes` bytes.
    fn write_to(&self, bytes: usize) {
        let have = std::fs::metadata(&self.path).unwrap().len() as usize;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.path)
            .unwrap();
        std::io::Write::write_all(&mut file, &self.whole[have..bytes]).unwrap();
        self.growing.grew(bytes as u64);
    }

    fn finish(&self) {
        self.write_to(self.whole.len());
        self.growing.done();
    }

    fn track(&self) -> Track {
        Track {
            growing: Some(self.growing.clone()),
            ..track(&self.path, "g")
        }
    }
}

fn failures(engine: &Engine) -> Vec<String> {
    events(engine)
        .into_iter()
        .filter_map(|event| match event {
            Event::Failed { why, .. } => Some(why),
            _ => None,
        })
        .collect()
}

#[test]
fn a_half_written_file_plays_what_is_there_waits_and_plays_on() {
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(download.whole.len() / 2);

    solo(&engine, download.track());
    let first = render(&engine, 2.0);
    // Past what was written less the decoder's lead: silence, no failure.
    let dry = render(&engine, 8.0);
    let waiting = failures(&engine);
    download.finish();
    let last = render(&engine, 2.0);

    assert!(at(&first, A_HZ, 1.0) > THERE, "silence at the start");
    assert!(at(&first, B_HZ, 1.0) < THERE / 2.0, "a wrong pitch");
    assert!(
        at(&dry, A_HZ, 7.0) < THERE / 2.0,
        "sound past the written part"
    );
    assert!(waiting.is_empty(), "failed while waiting: {waiting:?}");
    assert!(at(&last, A_HZ, 1.0) > THERE, "silence after the file grew");
}

#[test]
fn a_file_below_the_first_bytes_is_silent_until_done() {
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(100_000);

    solo(&engine, download.track());
    let waiting = render(&engine, 0.5);
    let failed = failures(&engine);
    download.finish();
    let playing = render(&engine, 0.5);

    assert!(peak(&waiting, 0, frames(0.5)) < 1e-6, "sound before done");
    assert!(failed.is_empty(), "failed while waiting: {failed:?}");
    assert!(at(&playing, A_HZ, 0.2) > THERE, "silence after done");
}

#[test]
fn a_failed_download_fails_the_source_with_its_text() {
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(300_000);

    solo(&engine, download.track());
    let _ = render(&engine, 0.2);
    download.growing.failed("connection lost");
    let _ = render(&engine, 0.2);

    assert_eq!(failures(&engine), vec!["connection lost".to_string()]);
}

#[test]
fn a_start_point_in_a_growing_file_waits_for_all_of_it() {
    const START_S: f64 = 5.0;
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    let engine = engine();
    download.write_to(download.whole.len() * 3 / 4);

    let source = Source {
        start_s: START_S,
        ..Source::new("g", download.track())
    };
    sing(&engine, vec![source], 0.0);
    let waiting = render(&engine, 1.0);
    let failed = failures(&engine);
    download.finish();
    let playing = render(&engine, 1.0);
    let position = engine.status().position_s;

    assert!(peak(&waiting, 0, frames(1.0)) < 1e-6, "sound before done");
    assert!(failed.is_empty(), "failed while waiting: {failed:?}");
    assert!(at(&playing, A_HZ, 0.5) > THERE, "silence after done");
    assert!((position - (START_S + 1.0)).abs() < 0.1, "at {position}");
}

#[test]
fn a_header_longer_than_the_first_bytes_is_waited_for_not_failed() {
    const JUNK: usize = 600 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let download = Download::with_junk(dir.path(), JUNK);
    let engine = engine();
    // Past the first bytes, not past the header.
    download.write_to(300_000);

    solo(&engine, download.track());
    let waiting = render(&engine, 0.5);
    let failed = failures(&engine);
    download.write_to(JUNK + 1_500_000);
    let playing = render(&engine, 1.0);

    assert!(failed.is_empty(), "failed in the header: {failed:?}");
    assert!(
        peak(&waiting, 0, frames(0.5)) < 1e-6,
        "sound before the audio"
    );
    assert!(
        at(&playing, A_HZ, 0.5) > THERE,
        "silence once the header is in"
    );
    assert!(at(&playing, B_HZ, 0.5) < THERE / 2.0, "a wrong pitch");
}

#[test]
fn a_volume_change_glides_without_a_jump() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let engine = engine();

    engine.set_volume(0.04);
    solo(&engine, track(&a, "a"));
    let low = render(&engine, 0.3);
    engine.set_volume(1.0);
    let high = render(&engine, 0.3);

    // The tone's own steepest step at full volume is about 0.0144; a jump of the gain
    // adds up to 0.24 to one step.
    let settled = frames(0.1) * 2;
    let out = [&low[settled..], &high[..]].concat();
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let step = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < MAX_STEP, "a step of {step} between two frames");
    assert!(at(&high, A_HZ, 0.25) > THERE, "silence after the change");
}

mod glide;
mod handover;
mod head;
mod heard;
mod level;
mod magic;
mod output;
mod pitch;
mod place;
mod rates;
mod scale;
mod shift;
mod stream;
mod tempo;
mod unchanged;
