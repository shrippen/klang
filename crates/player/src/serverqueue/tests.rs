use klang_navidrome::Song;

use super::*;

/// 2026-12-26T18:00:00Z
const T0: i64 = 1_798_308_000_000;
const HOUR: i64 = 3_600_000;

fn songs(ids: &[&str]) -> Vec<Song> {
    let song = |id: &&str| Song {
        id: id.to_string(),
        ..Song::default()
    };
    ids.iter().map(song).collect()
}

fn local(ids: &[&str], at: usize, position_s: f64) -> Kept {
    Kept {
        at: Some(at),
        position_s,
        songs: songs(ids),
        ..Kept::default()
    }
}

fn server(ids: &[&str], current: &str, position_s: f64, by: &str) -> Option<PlayQueue> {
    Some(PlayQueue {
        songs: songs(ids),
        current: Some(current.to_string()),
        position_s,
        // T0 + 1 h
        changed: "2026-12-26T19:00:00Z".to_string(),
        changed_by: by.to_string(),
    })
}

fn state(saved: Option<i64>, changed: i64, seen: Option<i64>) -> State {
    State {
        saved,
        changed,
        seen,
    }
}

fn here() -> Kept {
    local(&["a", "b"], 0, 10.0)
}

fn offered(news: News) -> Kept {
    match news {
        News::Offer(kept, _) => *kept,
        other => panic!("not offered: {other:?}"),
    }
}

#[test]
fn a_newer_queue_of_another_device_is_offered_with_its_place() {
    let found = server(&["c", "d"], "d", 63.5, "klang (handy)");
    let kept = offered(news(&state(Some(T0), 0, None), found, &here(), "geralt"));

    assert_eq!((kept.at, kept.position_s), (Some(1), 63.5));
    assert_eq!(kept.from.as_deref(), Some("handy"));
    assert_eq!(kept.changed, Some((T0 + HOUR) / 1000));
}

#[test]
fn another_program_is_named_as_it_calls_itself() {
    let found = server(&["c"], "c", 0.0, "Symfonium");
    let kept = offered(news(&State::default(), found, &here(), "geralt"));

    assert_eq!(kept.from.as_deref(), Some("Symfonium"));
}

#[test]
fn the_own_old_and_seen_are_no_news() {
    let other = || server(&["c"], "c", 0.0, "klang (handy)");
    let own = server(&["c"], "c", 0.0, "klang (geralt)");
    let cases = [
        (state(None, 0, None), own),
        (state(Some(T0 + 2 * HOUR), 0, None), other()),
        (state(None, T0 + 2 * HOUR, None), other()),
        (state(Some(T0), 0, Some(T0 + HOUR)), other()),
        (state(None, 0, None), None),
    ];
    for (state, found) in cases {
        let news = news(&state, found, &here(), "geralt");
        assert_eq!(news, News::Nothing, "{state:?}");
    }
}

/// Once saved, the server's own times decide, not this clock.
#[test]
fn a_fast_clock_here_hides_nothing_saved_since() {
    let found = server(&["c"], "c", 0.0, "klang (handy)");
    let state = state(Some(T0), T0 + 5 * HOUR, None);

    offered(news(&state, found, &here(), "geralt"));
}

#[test]
fn an_empty_or_equal_queue_is_not_listed() {
    let empty = server(&[], "", 0.0, "klang (handy)");
    let near = server(&["a", "b"], "a", 14.0, "klang (handy)");
    for found in [empty, near] {
        let news = news(&State::default(), found, &here(), "geralt");
        assert_eq!(news, News::Skip(T0 + HOUR));
    }

    let further = server(&["a", "b"], "a", 16.0, "klang (handy)");
    offered(news(&State::default(), further, &here(), "geralt"));
    let other_song = server(&["a", "b"], "b", 10.0, "klang (handy)");
    offered(news(&State::default(), other_song, &here(), "geralt"));
}

#[test]
fn songs_places_pauses_and_ends_are_saved_and_nothing_else() {
    let playing = Mark::of(&here(), Sound::On);
    assert!(!Mark::of(&local(&["a", "b"], 0, 90.0), Sound::On).moved(&playing));
    assert!(Mark::of(&local(&["a", "b"], 1, 0.0), Sound::On).moved(&playing));
    assert!(Mark::of(&local(&["a"], 0, 10.0), Sound::On).moved(&playing));

    let paused = Mark::of(&here(), Sound::Off);
    assert!(paused.moved(&playing));
    assert!(!playing.moved(&paused), "going on alone is not saved");

    let ended = Kept {
        ended: true,
        ..here()
    };
    assert!(Mark::of(&ended, Sound::On).moved(&playing));
}

#[test]
fn saves_wait_their_turn() {
    let now = Instant::now();
    assert!(due(None, SAVE_EVERY, now));
    assert!(!due(Some(now), SAVE_EVERY, now + SAVE_EVERY / 2));
    assert!(due(Some(now), SAVE_EVERY, now + SAVE_EVERY));
}
