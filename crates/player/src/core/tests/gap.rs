//! A card that changes its rate between two songs leaves a gap: the engine says the lead
//! ended before the next one began, and a song asked for from silence begins late. What is
//! shown and what the person does in between is about the song that comes.

use super::*;
use crate::{Pause, Queue};

/// `a`, `b` and `c` as a list: `a` plays, `b` follows it, and `a` has ended.
fn in_the_gap() -> (Run, Vec<Effect>) {
    let mut run = Run::new();
    run.step(Input::List {
        songs: vec![song("a"), song("b"), song("c")],
        at: 0,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a.clone() });
    run.picked("b", Transition::Gapless);
    let effects = run.engine(EngineEvent::Ended { id: a });
    (run, effects)
}

/// The id of the song the queue is at.
fn queued(queue: &Queue) -> &str {
    let at = queue
        .entries()
        .iter()
        .find(|e| Some(e.key) == queue.playing());
    &at.expect("an entry").song.id
}

fn logged(effects: &[Effect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Listen(song, _) => Some(song.id.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_song_coming_leads_as_soon_as_the_lead_ends() {
    let (mut run, effects) = in_the_gap();
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(queued(&run.core.queue()), "b");
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
    assert!(emitted(&effects).is_empty(), "{effects:?}");

    let b = run.id_of("b");
    let effects = run.engine(EngineEvent::Started { id: b.clone() });
    assert_eq!(emitted(&effects), [&Event::Playing(song("b"))]);
    let now = Effect::Scrobble(song("b"), Scrobble::NowPlaying);
    assert!(
        effects
            .iter()
            .any(|e| format!("{e:?}") == format!("{now:?}"))
    );
    assert_eq!(run.core.unheard(Some(&b)), None);
    assert_eq!(run.asks.len(), 2, "what follows b was not asked");
}

#[test]
fn a_skip_in_the_gap_goes_past_the_song_coming() {
    let (mut run, _) = in_the_gap();
    let effects = run.step(Input::Skip);
    assert_eq!(queued(&run.core.queue()), "c");
    assert_eq!(fetched(&effects), ["c"]);
    assert!(logged(&effects).is_empty(), "b was never heard");
}

#[test]
fn a_stop_in_the_gap_waits_at_the_song_coming() {
    let (mut run, _) = in_the_gap();
    let effects = run.step(Input::Stop);
    assert_eq!(queued(&run.core.queue()), "b");
    assert_eq!(run.core.queue().waits(), Some(0.0));
    assert!(logged(&effects).is_empty(), "b was never heard");
}

/// From silence nothing is named before it begins; over another song there is no gap in
/// what is shown.
#[test]
fn a_song_put_over_another_is_shown_before_it_begins() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Start {
        song: song("b"),
        how: Start::Cut,
    });
    run.local("b");
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
}

#[test]
fn a_seek_before_the_song_begins_is_where_it_stands() {
    let (mut run, _) = in_the_gap();
    run.step(Input::Sought(150.0));
    assert_eq!(run.core.unheard(None), Some((150.0, Some(200.0))));
    let effects = run.step(Input::Skip);
    assert!(logged(&effects).is_empty(), "b was never heard");
}

/// Between the engine's end of a song and the player hearing of it, the lead still sounds.
#[test]
fn a_lead_the_engine_no_longer_follows_stands_where_it_was() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 199.0 });
    assert_eq!(run.core.unheard(None), Some((199.0, Some(200.0))));
}

/// The person jumps on in the gap and that song cannot be fetched: the one coming stays.
#[test]
fn a_jump_that_fails_in_the_gap_leaves_the_song_coming() {
    let (mut run, _) = in_the_gap();
    let last = run.core.queue().entries()[2].key;
    run.step(Input::Jump(last));
    run.step(Input::FetchFailed {
        song: song("c"),
        why: "gone".into(),
    });
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(queued(&run.core.queue()), "b");
}

/// Back goes by where the song coming stands, not by what the engine still reports.
#[test]
fn back_well_into_the_song_coming_starts_it_over() {
    let (mut run, _) = in_the_gap();
    run.step(Input::Sought(150.0));
    let effects = run.step(Input::Back { position_s: 0.0 });
    assert_eq!(queued(&run.core.queue()), "b");
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Seek(0.0))),
        "{effects:?}"
    );
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
}
