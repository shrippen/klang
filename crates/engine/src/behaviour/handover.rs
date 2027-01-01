//! Hand-overs heard offline: what happens when the next track is asked for while a mix,
//! a fade or the voices are still under way. Each test is a path the scene got wrong once.

use super::*;
use crate::Event;
use crate::testwav::tone_at;

const C_HZ: f32 = 880.0;

/// B's level, read through a short window, relative to a full tone.
fn level(out: &[f32], hz: f32, seconds: f64) -> f32 {
    crate::testwav::heard(out, 2, hz, frames(seconds), WHOLE) / 0.25
}

#[test]
fn a_seek_with_a_crossfade_waiting_stays_on_the_track() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(1.0));
    let _ = render(&engine, 0.2);
    engine.seek(0.5);
    let _ = render(&engine, 0.1);

    assert_eq!(engine.status().playing.as_deref(), Some("a"));
    assert!(!events(&engine).contains(&Event::Started { id: "b".into() }));
}

/// The song leading out goes with the seek: the caller, who holds the scene, is told.
#[test]
fn a_seek_mid_mix_tells_of_the_song_it_left_behind() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 5, A_HZ);
    let b = tone_at(dir.path(), "b", 5, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Now(2.0));
    let _ = render(&engine, 0.5);
    events(&engine);
    engine.seek(1.0);
    let _ = render(&engine, 0.1);

    assert_eq!(events(&engine), [Event::Ended { id: "a".into() }]);
}

#[test]
fn the_next_track_asked_for_mid_mix_lets_the_mix_finish() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 5, A_HZ);
    let b = tone_at(dir.path(), "b", 5, B_HZ);
    let c = tone_at(dir.path(), "c", 5, C_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Now(2.0));
    let before = render(&engine, 0.5);
    follow(&engine, &mut lineup, track(&c, "c"), Join::Crossfade(1.0));
    let after = render(&engine, 0.1);

    let (was, now) = (level(&before, B_HZ, 0.4), level(&after, B_HZ, 0.0));
    assert!((now - was).abs() < 0.1, "B jumped from {was} to {now}");
    assert!(engine.status().mixing.is_some(), "the mix stopped");
}

#[test]
fn voices_taking_over_a_mix_keep_the_level_heard() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 5, A_HZ);
    let b = tone_at(dir.path(), "b", 5, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Now(2.0));
    let before = render(&engine, 0.5);
    sing(&engine, vec![voice(&b, "b", 1.0)], 1.0);
    let after = render(&engine, 0.1);

    let (was, now) = (level(&before, B_HZ, 0.4), level(&after, B_HZ, 0.0));
    assert!((now - was).abs() < 0.1, "B jumped from {was} to {now}");
}

#[test]
fn a_mix_whose_outgoing_track_ends_early_skips_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let b = tone_at(dir.path(), "b", 3, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    let _ = render(&engine, 1.5);
    follow(&engine, &mut lineup, track(&b, "b"), Join::Now(1.0));
    let _ = render(&engine, 1.5);

    // B began on a block's first frame and played every frame of the 141 blocks since.
    let rendered = frames(1.5).div_ceil(crate::mix::BLOCK) * crate::mix::BLOCK;
    let played = engine.status().rendered_s * f64::from(crate::testwav::RATE);
    let off = (played - rendered as f64).abs();
    assert!(off < 1.0, "B is {off} frames off");
}

#[test]
fn a_broken_track_waiting_is_reported_when_its_turn_comes() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let broken = dir.path().join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(
        &engine,
        &mut lineup,
        track(&broken, "x"),
        Join::Crossfade(1.0),
    );
    let _ = render(&engine, 0.3);
    let early = events(&engine);
    let _ = render(&engine, 2.5);

    let failed = |seen: &[Event]| seen.iter().any(|e| matches!(e, Event::Failed { .. }));
    assert!(!failed(&early), "reported long before its turn: {early:?}");
    assert!(failed(&events(&engine)), "never reported");
}

#[test]
fn the_next_track_after_voices_keeps_their_fade() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 5, A_HZ);
    let b = tone_at(dir.path(), "b", 5, B_HZ);
    let c = tone_at(dir.path(), "c", 5, C_HZ);
    let engine = engine();

    sing(&engine, vec![voice(&a, "a", 1.0)], 0.05);
    let _ = render(&engine, 0.3);
    let mut lineup = single(&engine, track(&b, "b"), 3.0);
    let before = render(&engine, 0.3);
    follow(&engine, &mut lineup, track(&c, "c"), Join::Crossfade(1.0));
    let after = render(&engine, 0.1);

    for (hz, name) in [(A_HZ, "A"), (B_HZ, "B")] {
        let (was, now) = (level(&before, hz, 0.25), level(&after, hz, 0.0));
        assert!(
            (now - was).abs() < 0.15,
            "{name} jumped from {was} to {now}"
        );
    }
}

#[test]
fn the_only_voice_failing_is_reported_but_not_idle() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    sing(&engine, vec![voice(&broken, "x", 1.0)], 0.05);
    let _ = render(&engine, 0.2);

    let seen = events(&engine);
    assert!(
        seen.iter().any(|e| matches!(e, Event::Failed { .. })),
        "{seen:?}"
    );
    assert!(!seen.contains(&Event::Idle), "{seen:?}");
}

#[test]
fn a_file_shorter_than_its_header_still_follows_gapless() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    // The header says 3 s; the data ends 300 frames after 2 s.
    let header = 44;
    let frame_bytes = 4;
    let kept = header + (2 * crate::testwav::RATE as usize + 300) * frame_bytes;
    let bytes = std::fs::read(&a).unwrap();
    std::fs::write(&a, &bytes[..kept]).unwrap();
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    let out = render(&engine, 2.5);

    let first = out
        .chunks(2)
        .position(|frame| frame[0] != 0.0)
        .expect("silence");
    let gap = (first..frames(2.4))
        .step_by(STEP)
        .find(|&frame| peak(&out, frame, STEP) < THERE * 2.0);
    assert_eq!(gap, None, "a gap at frame {gap:?}");
}

#[test]
fn a_track_following_itself_twice_waits_its_turn() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a1"));
    let _ = render(&engine, 1.0);
    follow(&engine, &mut lineup, track(&a, "a2"), Join::Crossfade(2.0));
    let _ = render(&engine, 1.5);
    follow(&engine, &mut lineup, track(&a, "a3"), Join::Crossfade(2.0));
    // The second copy began at 2 s and ends at 6 s: the third begins at 4 s, not before.
    let _ = render(&engine, 1.0);

    let started = events(&engine)
        .iter()
        .filter(|event| matches!(event, Event::Started { .. }))
        .count();
    assert_eq!(started, 2, "the third copy began early");
}

/// Called off while it waits: it has nothing to jump from and begins at its level.
#[test]
fn a_waiting_track_whose_curve_is_dropped_begins_full() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    let engine = engine();

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    lineup[1].ramps = vec![Ramp {
        plan: Plan::crossfade(0.5, 0.5),
        side: Side::Incoming,
        clock: "b".into(),
    }];
    sing(&engine, lineup.clone(), 0.0);
    let mut out = render(&engine, 0.5);
    lineup[1].ramps.clear();
    sing(&engine, lineup, 0.0);
    out.extend(render(&engine, 1.0));

    // Early in "b", past what the output holds back of "a": as loud as "a" was.
    let (full, first) = (peak(&out, frames(0.9), 480), peak(&out, frames(1.01), 480));
    assert!(first > full * 0.9, "{first} of {full}");
}
