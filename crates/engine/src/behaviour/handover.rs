//! Hand-overs heard offline: what happens when the next track is asked for while a mix,
//! a fade or the voices are still under way. Each test is a path the scene got wrong once.

use super::*;
use crate::testwav::tone_at;
use crate::{Event, Transition};

const C_HZ: f32 = 880.0;

/// B's level, read through a short window, relative to a full tone.
fn level(out: &[f32], hz: f32, seconds: f64) -> f32 {
    crate::testwav::heard(out, 2, hz, frames(seconds), WHOLE) / 0.25
}

#[test]
fn a_seek_with_a_crossfade_waiting_stays_on_the_track() {
    let dir = crate::testwav::dir("seekqueued");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Crossfade(1.0));
    let _ = render(&engine, 0.2);
    engine.seek(0.5);
    let _ = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(engine.status().playing.as_deref(), Some("a"));
    assert!(!events(&engine).contains(&Event::Started { id: "b".into() }));
}

#[test]
fn the_next_track_asked_for_mid_mix_lets_the_mix_finish() {
    let dir = crate::testwav::dir("midmix");
    let a = tone_at(&dir, "a", 5, A_HZ);
    let b = tone_at(&dir, "b", 5, B_HZ);
    let c = tone_at(&dir, "c", 5, C_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Now(2.0));
    let before = render(&engine, 0.5);
    engine.queue(track(&c, "c"), Transition::Crossfade(1.0));
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let (was, now) = (level(&before, B_HZ, 0.4), level(&after, B_HZ, 0.0));
    assert!((now - was).abs() < 0.1, "B jumped from {was} to {now}");
    assert!(engine.status().mixing.is_some(), "the mix stopped");
}

#[test]
fn voices_taking_over_a_mix_keep_the_level_heard() {
    let dir = crate::testwav::dir("voicemix");
    let a = tone_at(&dir, "a", 5, A_HZ);
    let b = tone_at(&dir, "b", 5, B_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Now(2.0));
    let before = render(&engine, 0.5);
    engine.voices(vec![voice(&b, "b", 1.0)], 1.0);
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let (was, now) = (level(&before, B_HZ, 0.4), level(&after, B_HZ, 0.0));
    assert!((now - was).abs() < 0.1, "B jumped from {was} to {now}");
}

#[test]
fn a_mix_whose_outgoing_track_ends_early_skips_nothing() {
    let dir = crate::testwav::dir("earlyend");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    let _ = render(&engine, 1.5);
    engine.queue(track(&b, "b"), Transition::Now(1.0));
    let _ = render(&engine, 1.5);
    let _ = std::fs::remove_dir_all(dir);

    // B began on a block's first frame and played every frame of the 141 blocks since.
    let rendered = frames(1.5).div_ceil(crate::mix::BLOCK) * crate::mix::BLOCK;
    let played = engine.status().position_s * f64::from(crate::testwav::RATE);
    let off = (played - rendered as f64).abs();
    assert!(off < 1.0, "B is {off} frames off");
}

#[test]
fn a_broken_track_waiting_is_reported_when_its_turn_comes() {
    let dir = crate::testwav::dir("brokenwait");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&broken, "x"), Transition::Crossfade(1.0));
    let _ = render(&engine, 0.3);
    let early = events(&engine);
    let _ = render(&engine, 2.5);
    let _ = std::fs::remove_dir_all(dir);

    let failed = |seen: &[Event]| seen.iter().any(|e| matches!(e, Event::Failed { .. }));
    assert!(!failed(&early), "reported long before its turn: {early:?}");
    assert!(failed(&events(&engine)), "never reported");
}

#[test]
fn the_next_track_after_voices_keeps_their_fade() {
    let dir = crate::testwav::dir("voicefade");
    let a = tone_at(&dir, "a", 5, A_HZ);
    let b = tone_at(&dir, "b", 5, B_HZ);
    let c = tone_at(&dir, "c", 5, C_HZ);
    let engine = engine();

    engine.voices(vec![voice(&a, "a", 1.0)], 0.05);
    let _ = render(&engine, 0.3);
    engine.queue(track(&b, "b"), Transition::Crossfade(3.0));
    let before = render(&engine, 0.3);
    engine.queue(track(&c, "c"), Transition::Crossfade(1.0));
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    for (hz, name) in [(A_HZ, "A"), (B_HZ, "B")] {
        let (was, now) = (level(&before, hz, 0.25), level(&after, hz, 0.0));
        assert!(
            (now - was).abs() < 0.15,
            "{name} jumped from {was} to {now}"
        );
    }
}

#[test]
fn a_track_following_itself_keeps_its_name() {
    let dir = crate::testwav::dir("itself");
    let a = tone_at(&dir, "a", 1, A_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&a, "a"), Transition::Crossfade(0.5));
    let _ = render(&engine, 0.1);
    let playing = engine.status().playing;
    let _ = render(&engine, 1.5);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(playing.as_deref(), Some("a"));
    let seen = events(&engine);
    let renamed = seen.iter().any(|event| format!("{event:?}").contains('~'));
    assert!(!renamed, "{seen:?}");
    assert!(seen.contains(&Event::Ended { id: "a".into() }), "{seen:?}");
}

#[test]
fn a_voice_asked_for_alone_is_reported_started() {
    let dir = crate::testwav::dir("voicealone");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    engine.voices(vec![voice(&a, "a", 1.0), voice(&b, "b", 0.5)], 0.05);
    let _ = render(&engine, 0.3);
    let _ = events(&engine);
    engine.queue(track(&a, "a"), Transition::Crossfade(0.5));
    let _ = render(&engine, 1.5);
    let _ = std::fs::remove_dir_all(dir);

    assert!(events(&engine).contains(&Event::Started { id: "a".into() }));
}

#[test]
fn the_only_voice_failing_is_reported_but_not_idle() {
    let dir = crate::testwav::dir("onlyvoice");
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    engine.voices(vec![voice(&broken, "x", 1.0)], 0.05);
    let _ = render(&engine, 0.2);
    let _ = std::fs::remove_dir_all(dir);

    let seen = events(&engine);
    assert!(
        seen.iter().any(|e| matches!(e, Event::Failed { .. })),
        "{seen:?}"
    );
    assert!(!seen.contains(&Event::Idle), "{seen:?}");
}

#[test]
fn a_file_shorter_than_its_header_still_follows_gapless() {
    let dir = crate::testwav::dir("shortfile");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 2, B_HZ);
    // The header says 3 s; the data ends 300 frames after 2 s.
    let header = 44;
    let frame_bytes = 4;
    let kept = header + (2 * crate::testwav::RATE as usize + 300) * frame_bytes;
    let bytes = std::fs::read(&a).unwrap();
    std::fs::write(&a, &bytes[..kept]).unwrap();
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Gapless);
    let out = render(&engine, 2.5);
    let _ = std::fs::remove_dir_all(dir);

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
    let dir = crate::testwav::dir("selftwice");
    let a = tone_at(&dir, "a", 4, A_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    let _ = render(&engine, 1.0);
    engine.queue(track(&a, "a"), Transition::Crossfade(2.0));
    let _ = render(&engine, 1.5);
    engine.queue(track(&a, "a"), Transition::Crossfade(2.0));
    // The second copy began at 2 s and ends at 6 s: the third begins at 4 s, not before.
    let _ = render(&engine, 1.0);
    let _ = std::fs::remove_dir_all(dir);

    let started = events(&engine)
        .iter()
        .filter(|event| matches!(event, Event::Started { .. }))
        .count();
    assert_eq!(started, 2, "the third copy began early");
}

#[test]
fn voices_over_a_track_following_itself_show_its_name() {
    let dir = crate::testwav::dir("voicealias");
    let a = tone_at(&dir, "a", 4, A_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&a, "a"), Transition::Crossfade(2.0));
    let _ = render(&engine, 1.5);
    engine.voices(vec![voice(&a, "a", 1.0)], 1.0);
    let _ = render(&engine, 0.2);
    let _ = std::fs::remove_dir_all(dir);

    let voices = engine.status().voices;
    assert!(voices.iter().all(|(id, _)| !id.contains('~')), "{voices:?}");
}
