//! What counts as heard of a song at its end: the last place told lags behind what was
//! rendered, all of which is heard.

use klang_engine::Event as EngineEvent;

use super::{Run, song};
use crate::core::{Effect, Input};
use crate::mixer::Transition;

fn listened(effects: &[Effect]) -> Vec<(String, f64)> {
    let heard = |effect: &Effect| match effect {
        Effect::Listen(song, seconds) => Some((song.id.clone(), *seconds)),
        _ => None,
    };
    effects.iter().filter_map(heard).collect()
}

/// A song shorter than the way to the ear ends before its place moved at all.
#[test]
fn a_song_that_ends_by_itself_was_heard_to_its_end() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Position {
        id: id.clone(),
        seconds: 0.0,
    });

    let effects = run.engine(EngineEvent::Ended { id });

    let length = f64::from(song("a").duration_s);
    assert_eq!(listened(&effects), [("a".to_string(), length)]);
}

#[test]
fn a_song_mixed_out_was_heard_to_where_the_mix_began() {
    const AT_S: f64 = 99.6;
    const MIX_S: f64 = 100.0;
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(8.0));
    let (a, b) = (run.id_of("a"), run.id_of("b"));
    run.step(Input::Position {
        id: a.clone(),
        seconds: AT_S,
    });

    run.engine(EngineEvent::Mixing {
        from: a.clone(),
        to: b.clone(),
        from_s: MIX_S,
    });
    run.engine(EngineEvent::Started { id: b });
    let effects = run.engine(EngineEvent::Ended { id: a });

    assert_eq!(listened(&effects), [("a".to_string(), MIX_S)]);
}
