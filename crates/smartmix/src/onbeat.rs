//! A short mix that starts on a bar of the song playing, wherever it is. That song keeps its
//! tempo; the next comes in at it and glides back to its own after the mix.
//!
//! ```text
//! A's bars   |    |    |    |    |    |
//!               ^ from  |- mix -|
//! B's bars            |    |    |    |   |   |  its tempo, after: back to its own
//! ```

use klang_dsp::{Plan, WayBack};

use crate::Refusal;
use crate::analysis::SongBeats;
use crate::grid;
use crate::plan;
use crate::record::EndBeats;
use crate::style::Style;
use crate::way_back::way_back;

/// Bars the mix lasts: the person asked to move on.
const MIX_BARS: usize = 2;
/// The bar line it starts on lies at most this many bar lengths ahead; further, a break
/// without bars lies between.
const WAIT_BARS: f64 = 1.25;
const BEATS_PER_BAR: f64 = 4.0;
/// Rounding of a sum of beats.
const SLACK_S: f64 = 1e-6;
/// Bars on either side that steady the ones mixed over.
const AROUND: usize = 4;

/// The bars `from..=from + MIX_BARS` of `song`, steadied by those around them.
fn steadied(song: &SongBeats, from: usize) -> Option<EndBeats> {
    let low = from.saturating_sub(AROUND);
    let high = (from + MIX_BARS + 1 + AROUND).min(song.downbeats.len());
    let around = EndBeats {
        bpm: song.bpm,
        confidence: song.confidence,
        residual_ms: 0.,
        downbeat_confidence: 1.,
        key: None,
        downbeats: song.downbeats.get(low..high)?.to_vec(),
        loudness_db: song.loudness_db.get(low..high.checked_sub(1)?)?.to_vec(),
    };
    let bars = from - low..=from - low + MIX_BARS;

    Some(EndBeats {
        downbeats: grid::steady(&around).get(bars.clone())?.to_vec(),
        loudness_db: around.loudness_db.get(*bars.start()..*bars.end())?.to_vec(),
        ..around
    })
}

/// The first bar line of `song` at or after `from_s`, for a skip that cannot mix on the
/// beat; `None` where a break without bars lies between, or no line is left.
pub fn next_bar(song: &SongBeats, from_s: f64) -> Option<f64> {
    let lines = &song.downbeats;
    let first = lines.partition_point(|&at| at < from_s);
    let raw = *lines.get(first)?;
    if song.doubted.contains(&first) {
        return None;
    }
    let before = || first.checked_sub(1).map(|k| raw - lines[k]);
    let bar = lines
        .get(first + 1)
        .map(|&after| after - raw)
        .or_else(before)?;
    let at = steadied(song, first).map_or(raw, |tail| tail.downbeats[0]);
    (at - from_s <= bar * WAIT_BARS).then_some(at)
}

/// The first beat of `song` at or after `from_s`, where only its beats are sure.
pub fn next_beat(song: &SongBeats, from_s: f64) -> Option<f64> {
    let lines = &song.downbeats;
    let after = lines.partition_point(|&at| at < from_s);
    let before = after.saturating_sub(1);
    // The bar `from_s` lies in, or the one next to it.
    let k = before.min(lines.len().checked_sub(2)?);
    let bar = lines[k + 1] - lines[k];
    let usual = f64::from(240.0 / song.bpm);

    let beat = bar / BEATS_PER_BAR;
    let from_line = ((from_s - lines[before]) / beat).ceil() * beat;
    let near = from_line.abs() <= bar + SLACK_S && lines[before] - from_s < bar;
    (near && bar <= usual * WAIT_BARS).then(|| lines[before] + from_line)
}

/// The plan for mixing out of `song` into `head_b`, starting on the first bar of `song` at or
/// after `from_s`. `heard_at` gives the time a second of `song` is heard: the second itself,
/// or what a glide of its own makes of it. `moved` are the semitones `song` itself is heard
/// moved by there: the key that sounds counts.
pub fn plan_from(
    song: &SongBeats,
    from_s: f64,
    head_b: &EndBeats,
    style: &Style,
    moved: i8,
    heard_at: impl Fn(f64) -> f64,
) -> Result<(Plan, Option<WayBack>), Refusal> {
    let first = song.downbeats.partition_point(|&at| at < from_s);
    // No mix over bars whose count is not known.
    if (first..=first + MIX_BARS).any(|bar| song.doubted.contains(&bar)) {
        return Err(Refusal::NoFit);
    }
    let tail = steadied(song, first).ok_or(Refusal::NoFit)?;
    let bar = tail.downbeats[1] - tail.downbeats[0];
    if tail.downbeats[0] - from_s > bar * WAIT_BARS {
        return Err(Refusal::NoFit);
    }

    let a: Vec<f64> = tail.downbeats.iter().map(|&at| heard_at(at)).collect();
    let b = grid::steady(head_b);
    let b = b.get(..a.len()).ok_or(Refusal::NoFit)?;
    let (mut plan, speed) = plan::onto(&a, b, tail.downbeats[0], style).ok_or(Refusal::NoFit)?;
    // The key around the middle of the mix.
    let playing = song.key_at(tail.downbeats[1]).map(|key| key.raised(moved));
    plan.pitch = crate::pitch(playing, head_b.key, plan.length);
    let back = way_back(speed, plan.length, a[MIX_BARS] - a[MIX_BARS - 1]);
    Ok((plan, back))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::{Key, Mode};

    const BAR_S: f64 = 2.;

    fn song(bars: usize) -> SongBeats {
        SongBeats {
            bpm: 120.,
            confidence: 1.,
            downbeats: (0..bars).map(|k| k as f64 * BAR_S).collect(),
            loudness_db: vec![-12.; bars],
            doubted: Vec::new(),
            keys: Vec::new(),
        }
    }

    fn head() -> EndBeats {
        EndBeats {
            downbeats: (0..9).map(|k| 0.5 + k as f64 * BAR_S).collect(),
            loudness_db: vec![-12.; 8],
            ..EndBeats::fixture()
        }
    }

    #[test]
    fn the_mix_starts_on_the_next_bar_and_b_on_its_first() {
        let (plan, _) =
            plan_from(&song(40), 10.3, &head(), &Style::default(), 0, |at| at).expect("a plan");

        assert!((plan.start - 12.).abs() < 1e-9, "{}", plan.start);
        assert!((plan.entry - 0.5).abs() < 1e-9, "{}", plan.entry);
        assert!((plan.length - 2. * BAR_S).abs() < 1e-9);
    }

    /// The owner: the song playing keeps its tempo; the next one comes in at it.
    #[test]
    fn a_keeps_its_tempo_and_b_comes_in_at_it() {
        let faster = EndBeats {
            downbeats: (0..9).map(|k| 0.5 + k as f64 * 1.9).collect(),
            ..head()
        };

        let (plan, back) =
            plan_from(&song(40), 10.3, &faster, &Style::default(), 0, |at| at).expect("a plan");

        assert!(plan.outgoing.speed.iter().all(|&speed| speed == 1.));
        // 1.9 s bars played as long as 2 s ones.
        assert!(plan.incoming.speed.iter().all(|&speed| speed == 1.));
        assert!((back.expect("a way back").from - 0.95).abs() < 1e-5);
        assert!((plan.length - 2. * BAR_S).abs() < 1e-9);
    }

    /// A itself still gliding, 5 % fast: B comes in at what is heard.
    #[test]
    fn b_comes_in_at_the_tempo_a_is_heard_at() {
        let (plan, back) = plan_from(&song(40), 10.3, &head(), &Style::default(), 0, |at| {
            at / 1.05
        })
        .expect("a plan");

        assert!((back.expect("a way back").from - 1.05).abs() < 1e-5);
        assert!((plan.length - 2. * BAR_S / 1.05).abs() < 1e-9);
    }

    fn major(tonic: u8) -> Option<Key> {
        Some(Key {
            tonic,
            mode: Mode::Major,
        })
    }

    /// The semitone the next song is moved by: `None` as it is.
    fn moved(song: &SongBeats, from_s: f64, lead_moved: i8) -> Option<i8> {
        let head = EndBeats {
            key: major(11),
            ..head()
        };
        let style = Style::default();
        let (plan, _) =
            plan_from(song, from_s, &head, &style, lead_moved, |at| at).expect("a plan");
        assert!(plan.incoming.speed.iter().all(|&speed| speed == 1.));
        plan.pitch.map(|way| (12. * way.from.log2()).round() as i8)
    }

    /// B major against C major where the mix falls: up one. Against what sounds there: a
    /// song moved up one itself sounds D flat, which B major mixes with as it is.
    #[test]
    fn a_skip_mixes_by_the_key_that_sounds_there() {
        let mut keyed = song(100);
        keyed.keys = vec![major(0); 18];

        assert_eq!(moved(&keyed, 10.3, 0), Some(1));
        assert_eq!(moved(&keyed, 10.3, 1), None);

        // Further on the song is in F sharp major, which B major mixes with.
        keyed.keys[9..].fill(major(6));
        assert_eq!(moved(&keyed, 10.3, 0), Some(1));
        assert_eq!(moved(&keyed, 150., 0), None);
    }

    #[test]
    fn the_next_bar_line_also_where_no_mix_fits() {
        assert_eq!(next_bar(&song(40), 10.3), Some(12.));
        // The last line: no two bars to mix over.
        assert_eq!(next_bar(&song(7), 10.3), Some(12.));
        assert_eq!(next_bar(&song(6), 10.3), None);
        let mut broken = song(40);
        broken.downbeats.drain(6..12);
        assert_eq!(next_bar(&broken, 10.3), None);
    }

    #[test]
    fn the_next_beat_lies_a_quarter_of_a_bar_on() {
        let on = |song: &SongBeats, from_s, at: f64| {
            let found = next_beat(song, from_s).expect("a beat");
            assert!((found - at).abs() < 1e-9, "{from_s}: {found}");
        };
        on(&song(40), 10.3, 10.5);
        on(&song(40), 12., 12.);
        // Before the first line and after the last, within a bar.
        let late = SongBeats {
            downbeats: vec![8.1, 10.1],
            ..song(0)
        };
        on(&late, 7.9, 8.1);
        on(&late, 11.2, 11.6);
        assert_eq!(next_beat(&late, 12.3), None);
        let mut broken = song(40);
        broken.downbeats.drain(6..12);
        assert_eq!(next_beat(&broken, 15.), None);
    }

    #[test]
    fn no_skip_goes_by_a_line_where_the_count_slipped() {
        let mut slipped = song(40);
        // The lines at 12 s and 14 s.
        slipped.doubted = vec![6, 7];
        let refused = Err(Refusal::NoFit);
        let planned = |from_s| {
            plan_from(&slipped, from_s, &head(), &Style::default(), 0, |at| at).map(|_| ())
        };

        assert_eq!(next_bar(&slipped, 10.3), None);
        assert_eq!(next_beat(&slipped, 10.3), Some(10.5));
        assert!(slipped.doubts(10.3));
        assert_eq!(planned(10.3), refused);
        // Two bars before it: the mix would end on a doubted line.
        assert_eq!(planned(7.), refused);
        assert_eq!(next_bar(&slipped, 15.), Some(16.));
        assert!(planned(15.).is_ok());
    }

    #[test]
    fn jittery_bars_are_steadied() {
        let mut jittery = song(40);
        for (i, at) in jittery.downbeats.iter_mut().enumerate() {
            *at += 0.03 * (i as f64 * 1.7).sin();
        }

        let (plan, _) =
            plan_from(&jittery, 10.3, &head(), &Style::default(), 0, |at| at).expect("a plan");

        assert!((plan.start - 12.).abs() < 0.02, "{}", plan.start);
    }

    #[test]
    fn a_break_or_too_few_bars_left_are_refused() {
        let mut broken = song(40);
        broken.downbeats.drain(6..12);
        broken.loudness_db.truncate(34);
        let refused = Err(Refusal::NoFit);

        assert_eq!(
            plan_from(&broken, 10.3, &head(), &Style::default(), 0, |at| at),
            refused
        );
        assert_eq!(
            plan_from(&song(8), 10.3, &head(), &Style::default(), 0, |at| at),
            refused
        );
        assert_eq!(
            plan_from(&song(0), 0., &head(), &Style::default(), 0, |at| at),
            refused
        );
    }
}
