//! The sleep timer: after a while, fade and pause; at the end of the song, pause there.

use std::time::Duration;

use klang_engine::Event as EngineEvent;

use super::Run;
use crate::core::{Effect, Input, Rest, Sleep};
use crate::mixer::Transition;

const MINUTES: u64 = 15;

fn after() -> Sleep {
    Sleep::After(Duration::from_secs(MINUTES * 60))
}

fn hushes(effects: &[Effect]) -> Vec<f32> {
    let shares = effects.iter().filter_map(|effect| match effect {
        Effect::Hush(share) => Some(*share),
        _ => None,
    });
    shares.collect()
}

fn paused(effects: &[Effect]) -> bool {
    effects.iter().any(|effect| matches!(effect, Effect::Pause))
}

impl Run {
    /// Time passes by `seconds`, then the core is told.
    fn later(&mut self, seconds: u64) -> Vec<Effect> {
        self.now += Duration::from_secs(seconds);
        self.step(Input::Tick)
    }
}

#[test]
fn after_the_minutes_the_music_fades_out_and_pauses_and_the_timer_is_off() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Sleep(after()));

    let effects = run.later(MINUTES * 60 - 1);
    assert!(effects.is_empty(), "nothing before the time");
    assert_eq!(run.core.rest(run.now), Rest::Left(1.0));

    let fading = run.later(5);
    let shares = hushes(&fading);
    assert_eq!(shares.len(), 1);
    assert!(shares[0] > 0.0 && shares[0] < 1.0, "half way: {shares:?}");
    assert!(!paused(&fading));

    let later = hushes(&run.later(1));
    assert!(later[0] < shares[0], "the volume keeps falling");

    let end = run.later(10);
    assert_eq!(hushes(&end), [0.0]);
    assert!(paused(&end));
    assert_eq!(run.core.rest(run.now), Rest::Off);
    assert!(run.later(60).is_empty(), "it fires once");
}

#[test]
fn off_cancels_the_timer_and_a_fade_comes_back_to_full_volume() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Sleep(after()));
    run.step(Input::Sleep(Sleep::Off));
    assert!(run.later(MINUTES * 60 + 60).is_empty());

    run.step(Input::Sleep(after()));
    run.later(MINUTES * 60 + 3);
    let effects = run.step(Input::Sleep(Sleep::Off));
    assert_eq!(hushes(&effects), [1.0]);
    assert!(run.later(60).is_empty());
}

#[test]
fn at_the_song_end_the_music_pauses_and_the_next_song_waits_in_the_queue() {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    run.picked("b", Transition::Gapless);
    assert_eq!(run.ids().len(), 2, "b queued behind a");

    // Armed: b leaves the scene, and when it is picked again it stays out.
    run.step(Input::Sleep(Sleep::SongEnd));
    assert_eq!(run.ids(), [run.id_of("a")]);
    run.picked("b", Transition::Gapless);
    assert_eq!(run.ids(), [run.id_of("a")]);
    assert_eq!(run.core.rest(run.now), Rest::SongEnd);

    let id = run.id_of("a");
    let effects = run.engine(EngineEvent::Ended { id });
    assert!(paused(&effects));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Fetch(_))));
    assert_eq!(run.order(), "a [b] c");
    assert_eq!(run.core.queue().waits(), Some(0.0));
    assert_eq!(run.core.rest(run.now), Rest::Off);

    // Play goes on with b, from its start.
    run.step(Input::Paused);
    let effects = run.step(Input::Resumed);
    assert!(effects.iter().any(|e| matches!(e, Effect::Resume)));
    assert_eq!(run.ids(), [run.id_of("b")]);
}

#[test]
fn off_before_the_song_end_lets_the_next_song_mix_in_again() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.picked("b", Transition::Gapless);
    run.step(Input::Sleep(Sleep::SongEnd));
    run.step(Input::Sleep(Sleep::Off));
    run.picked("b", Transition::Gapless);
    assert_eq!(run.ids().len(), 2);

    let id = run.id_of("a");
    let effects = run.engine(EngineEvent::Ended { id });
    assert!(!paused(&effects));
}
