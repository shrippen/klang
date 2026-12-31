//! Where the two songs of a transition meet, as the status tells it.

use klang_dsp::{DeckCurves, Plan};
use klang_engine::Event as EngineEvent;
use klang_smartmix::{EndBeats, Style};

use super::{CROSSFADE_S, Input, Run};
use crate::Meeting;
use crate::core::Handover;
use crate::mixer::Transition;

/// Seconds the engine found the songs to be; the server's metadata says 200.
const MEASURED_S: f64 = 201.5;
/// What two downbeats may be apart and still count as lying on each other.
const ON_BEAT_S: f64 = 0.03;

/// "a" plays, measured, and "b" waits as `transition` says.
fn waiting(transition: Transition) -> Run {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Measured {
        id,
        length_s: MEASURED_S,
    });
    run.picked("b", transition);
    run
}

fn coming(run: &Run) -> Handover {
    run.core.upcoming().expect("a handover")
}

/// The second of each song `t` seconds into the mix, as the path's reader works it out.
fn at(path: &[Meeting], t: f64) -> (f64, f64) {
    let (first, last) = (path[0], path[path.len() - 1]);
    if t <= first.t {
        return (first.from_s + t - first.t, first.to_s + t - first.t);
    }
    if t >= last.t {
        return (last.from_s + t - last.t, last.to_s + t - last.t);
    }
    let next = path.iter().position(|p| p.t >= t).expect("inside");
    let (a, b) = (path[next - 1], path[next]);
    let share = (t - a.t) / (b.t - a.t);
    (
        a.from_s + (b.from_s - a.from_s) * share,
        a.to_s + (b.to_s - a.to_s) * share,
    )
}

/// When the second `to_s` of the incoming song is heard.
fn when_to(path: &[Meeting], to_s: f64) -> f64 {
    let (mut low, mut high) = (-100.0, 200.0);
    for _ in 0..60 {
        let mid = (low + high) / 2.0;
        match at(path, mid).1 < to_s {
            true => low = mid,
            false => high = mid,
        }
    }
    low
}

#[test]
fn gapless_begins_the_next_song_where_the_measured_one_ends() {
    let mixed = coming(&waiting(Transition::Gapless));

    assert_eq!((mixed.from.id.as_str(), mixed.to.id.as_str()), ("a", "b"));
    assert_eq!(
        mixed.path,
        [Meeting {
            t: 0.0,
            from_s: MEASURED_S,
            to_s: 0.0
        }]
    );
}

#[test]
fn a_crossfade_begins_its_seconds_before_the_end() {
    let path = coming(&waiting(Transition::Crossfade(CROSSFADE_S))).path;

    assert_eq!(at(&path, 0.0), (MEASURED_S - CROSSFADE_S, 0.0));
    assert_eq!(at(&path, CROSSFADE_S), (MEASURED_S, CROSSFADE_S));
    assert_eq!(path.len(), 2);
}

#[test]
fn without_a_measured_length_the_servers_counts() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Gapless);

    assert_eq!(coming(&run).path[0].from_s, 200.0);
}

/// A server's plan may change the speed of both songs.
#[test]
fn a_plans_speeds_move_both_songs() {
    let mut plan = Plan::crossfade(100.0, 10.0);
    plan.start = 150.0;
    plan.entry = 4.0;
    let speeds = |speed| DeckCurves {
        speed: vec![speed; plan.outgoing.volume.len()],
        ..plan.outgoing.clone()
    };
    (plan.outgoing, plan.incoming) = (speeds(0.96), speeds(1.02));

    let path = coming(&waiting(Transition::Plan(plan))).path;
    let (from, to) = at(&path, 10.0);

    assert!((from - 159.6).abs() < 0.01, "{from}");
    assert!((to - 14.2).abs() < 0.01, "{to}");
    // Even speeds need no points in between.
    assert_eq!(path.len(), 2, "{path:?}");
}

/// Bars of `bar_s` seconds from `from`.
fn beats(from: f64, bar_s: f64, bars: usize) -> EndBeats {
    let downbeats: Vec<f64> = (0..=bars).map(|k| from + k as f64 * bar_s).collect();
    EndBeats {
        bpm: (240.0 / bar_s) as f32,
        loudness_db: vec![-12.0; bars],
        downbeats,
        confidence: 1.0,
        residual_ms: 5.0,
        downbeat_confidence: 1.0,
        key: None,
        key_margin: 0.0,
    }
}

/// The smart mix's own plan: on its way through the mix the next song's bars are heard
/// with the song's.
#[test]
fn a_smart_mix_lays_the_bars_of_both_songs_on_each_other() {
    let (a, b) = (beats(100.0, 1.94, 40), beats(0.5, 2.0, 40));
    let plan = klang_smartmix::plan(&a, &b, &Style::default()).expect("a plan");
    let (entry, ramp, length) = (plan.entry, 4.0, plan.length);

    let path = coming(&waiting(Transition::Plan(plan))).path;

    // B's bars from where the ramp ends to the end of the mix.
    let mixed: Vec<f64> = b
        .downbeats
        .iter()
        .copied()
        .filter(|&bar| bar >= entry + ramp - 1e-6 && bar <= entry + length + 1e-6)
        .collect();
    assert!(mixed.len() > 4, "{mixed:?}");
    for bar in mixed {
        let from = at(&path, when_to(&path, bar)).0;
        let near = a
            .downbeats
            .iter()
            .map(|beat| (beat - from).abs())
            .fold(f64::MAX, f64::min);
        assert!(near < ON_BEAT_S, "B's bar {bar} at A's {from}: {near}");
    }
}

#[test]
fn once_the_next_song_is_on_how_it_came_in_stays() {
    let mut run = waiting(Transition::Crossfade(CROSSFADE_S));
    let planned = coming(&run);
    let b = run.id_of("b");

    run.engine(EngineEvent::Started { id: b });

    assert_eq!(run.core.mixed(), Some(planned));
    assert_eq!(run.core.upcoming(), None);
}

/// After a jump within the song, what was heard is not what the path says.
#[test]
fn a_seek_forgets_how_the_song_came_in() {
    let mut run = waiting(Transition::Crossfade(CROSSFADE_S));
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b });

    run.step(Input::Sought(30.0));

    assert_eq!(run.core.mixed(), None);
}

/// Sought past the planned start, or picked only after it: the mix begins where the song
/// then is, and is told so.
#[test]
fn a_mix_begun_late_is_told_from_where_it_began() {
    let mut run = waiting(Transition::Crossfade(CROSSFADE_S));
    let (a, b) = (run.id_of("a"), run.id_of("b"));
    let late = MEASURED_S - 2.0;
    run.step(Input::Sought(late));

    run.engine(EngineEvent::Mixing {
        from: a,
        to: b.clone(),
        from_s: late,
    });
    run.engine(EngineEvent::Started { id: b });

    let path = run.core.mixed().expect("a handover").path;
    assert_eq!(at(&path, 0.0), (late, 0.0));
    // It goes out at its own end, not at the fade's.
    let last = path[path.len() - 1];
    assert_eq!((last.t, last.from_s, last.to_s), (2.0, MEASURED_S, 2.0));
}

/// The song ran out before the next one began: no mix at all.
#[test]
fn a_song_that_ran_out_first_hands_over_at_its_end() {
    let mut run = waiting(Transition::Crossfade(CROSSFADE_S));
    let (a, b) = (run.id_of("a"), run.id_of("b"));

    run.engine(EngineEvent::Ended { id: a });
    run.engine(EngineEvent::Started { id: b });

    let path = run.core.mixed().expect("a handover").path;
    assert_eq!(
        path,
        [Meeting {
            t: 0.0,
            from_s: MEASURED_S,
            to_s: 0.0
        }]
    );
}

#[test]
fn a_song_cut_to_by_hand_came_in_by_no_transition() {
    let mut run = waiting(Transition::Gapless);
    run.step(Input::Start {
        song: super::song("c"),
        how: crate::Start::Cut,
    });
    run.local("c");

    assert_eq!(run.core.mixed(), None);
    assert_eq!(run.core.upcoming(), None);
}
