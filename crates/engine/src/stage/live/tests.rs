//! One source against a pool that comes late.

use super::*;
use crate::deck::{Decoding, Feed};
use crate::testwav::{RATE, tone_at};

const BLOCK: usize = 512;
/// Blocks the pool stalls: a third of a second.
const STALL: usize = 30;
/// Where the source's time stands when it is heard again.
const FROM_S: f64 = 0.5;

#[test]
fn a_loop_of_unknown_length_opens_its_next_round_at_once() {
    assert!(opens_next(None));
    assert!(opens_next(Some(LOOP_AHEAD_S / 2.0)));
    assert!(!opens_next(Some(LOOP_AHEAD_S * 2.0)));
}

/// A sounding source whose deck the test feeds, and that feed.
fn by_hand(dir: &std::path::Path, spatial: &mut Spatial) -> (Live, Feed, Opener) {
    let track = crate::Track {
        id: "a".into(),
        path: tone_at(dir, "a", 10, 440.0),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    let opener = Opener {
        rate: RATE,
        decoding: Decoding::Pool,
    };
    let source = Source {
        start_s: FROM_S,
        ..Source::new("a", track.clone())
    };
    let spot = spatial.spot(RATE, source.place);
    let mut live = Live::open(source, opener, 1.0, spot);
    let (deck, feed) = Deck::by_hand(track, RATE, FROM_S);
    live.deck = Some(deck);
    live.state = State::Sounding;
    (live, feed, opener)
}

/// The pool's rounds until the deck holds `frames`.
fn deliver(live: &Live, feed: &mut Feed, frames: usize) {
    while !live.stocked(frames) {
        feed.step();
    }
}

fn render(live: &mut Live, opener: Opener, spatial: &mut Spatial, blocks: usize) {
    let (mut out, mut scratch) = (vec![0.0; BLOCK * 2], vec![0.0; BLOCK * 2]);
    for _ in 0..blocks {
        live.mix(opener, spatial, 0, None, &mut out, &mut scratch);
    }
}

fn seconds(blocks: usize) -> f64 {
    (blocks * BLOCK) as f64 / f64::from(RATE)
}

/// Heard again, its deck gets just far enough to reach its time, then the pool stalls.
#[test]
fn a_deck_dry_after_catching_up_keeps_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let mut spatial = Spatial::new(RATE, klang_dsp::Hearing::Speakers);
    let (mut live, mut feed, opener) = by_hand(dir.path(), &mut spatial);
    live.catching_up = true;

    deliver(&live, &mut feed, BLOCK + 64);
    render(&mut live, opener, &mut spatial, 1 + STALL);
    // The pool is back and gets well ahead.
    for _ in 0..4 {
        deliver(&live, &mut feed, RATE as usize / 2);
        render(&mut live, opener, &mut spatial, 2);
    }

    let expected = FROM_S + seconds(1 + STALL + 8);
    let position = live.position();
    assert!(!live.catching_up, "never caught up");
    assert!(
        (position - expected).abs() < 0.02,
        "at {position} s, its time says {expected} s"
    );
}

/// A song that was never away goes on where it stood: nothing is skipped.
#[test]
fn a_song_run_dry_goes_on_where_it_stood() {
    let dir = tempfile::tempdir().unwrap();
    let mut spatial = Spatial::new(RATE, klang_dsp::Hearing::Speakers);
    let (mut live, mut feed, opener) = by_hand(dir.path(), &mut spatial);

    deliver(&live, &mut feed, BLOCK + 64);
    render(&mut live, opener, &mut spatial, 1 + STALL);
    let stood = live.position();
    deliver(&live, &mut feed, RATE as usize / 2);
    render(&mut live, opener, &mut spatial, 1);

    let moved = live.position() - stood;
    assert!((moved - seconds(1)).abs() < 0.001, "moved {moved} s");
}

/// Heard again while its file loaded, its deck reads from the start. The download done, it
/// jumps to its time instead of reading on to it.
#[test]
fn a_deck_read_from_the_start_jumps_once_the_file_is_whole() {
    const AT_S: f64 = 8.0;
    let dir = tempfile::tempdir().unwrap();
    let mut spatial = Spatial::new(RATE, klang_dsp::Hearing::Speakers);
    let (mut live, _, opener) = by_hand(dir.path(), &mut spatial);
    let growing = crate::Growing::new();
    live.source.track.growing = Some(growing.clone());
    // From the start, and fed no further than its first second.
    let (deck, mut feed) = Deck::by_hand(live.source.track.clone(), RATE, 0.0);
    live.deck = Some(deck);
    live.catching_up = true;
    live.at_s = AT_S;
    growing.grew(std::fs::metadata(&live.source.track.path).unwrap().len());
    growing.done();
    deliver(&live, &mut feed, RATE as usize / 2);

    render(&mut live, opener, &mut spatial, 1);

    let position = live.deck.as_ref().map_or(0.0, Deck::position);
    assert!(position >= AT_S, "still reading at {position} s");
}

/// Skipping costs the render thread: a block moves a deck on by a bounded stretch only.
#[test]
fn a_block_skips_no_more_than_its_share() {
    let dir = tempfile::tempdir().unwrap();
    let mut spatial = Spatial::new(RATE, klang_dsp::Hearing::Speakers);
    let (mut live, mut feed, opener) = by_hand(dir.path(), &mut spatial);
    live.catching_up = true;
    live.at_s = FROM_S + 5.0;
    deliver(&live, &mut feed, RATE as usize / 2);

    render(&mut live, opener, &mut spatial, 1);

    let moved = live.deck.as_ref().map_or(0.0, Deck::position) - FROM_S;
    let share = seconds(SKIP_AHEAD);
    assert!(moved <= share + 0.001, "{moved} s in a block, not {share}");
}

/// A seek while it catches up is a seek like any other: its time stands while the file is
/// not there yet.
#[test]
fn a_seek_while_catching_up_stands_where_it_went() {
    const TO_S: f64 = 6.0;
    let dir = tempfile::tempdir().unwrap();
    let mut spatial = Spatial::new(RATE, klang_dsp::Hearing::Speakers);
    let (mut live, _, opener) = by_hand(dir.path(), &mut spatial);
    // Loading: a start point waits for the whole file.
    live.source.track.growing = Some(crate::Growing::new());
    live.catching_up = true;

    live.reopen(opener, TO_S);
    render(&mut live, opener, &mut spatial, STALL);

    let position = live.position();
    assert!(
        (position - TO_S).abs() < 0.001,
        "at {position} s, not {TO_S} s"
    );
}
