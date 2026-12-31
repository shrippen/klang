//! Skipping on the beat: the next song comes in on the next bar, where it can.
//!
//! ```text
//!  a: bars every 2 s from 0      "a" at 10.3 s, skip ──▶ b begins at a's 12 s
//!  b: bars every 2 s from 0.5    b from its 0.5 s
//! ```

use std::time::Duration;

use klang_engine::{Begin, Event as EngineEvent, Loss, Side, Source};
use klang_smartmix::{EndBeats, SongBeats, Style};

use super::dj::{Set, fresh, own};
use super::{CROSSFADE_S, Effect, Input, Loudness, Run, song, tuned, voice};
use crate::core::{Edit, Found, Guests, Repeat, Sleep, Spot, Tempo, Tuning, Wanted};
use crate::mixer::{Made, Transition};
use crate::settings::Dj;

#[cfg(feature = "demo")]
mod heard;
mod random;
mod shift;
mod way_back;

const BAR_S: f64 = 2.0;
const B_FIRST_S: f64 = 0.5;
/// Where "a" is when the person skips, and the bar line after it.
const AT_S: f64 = 10.3;
const BAR_AHEAD_S: f64 = 12.0;

fn grid(bar_s: f64, bars: usize) -> SongBeats {
    SongBeats {
        bpm: (240.0 / bar_s) as f32,
        confidence: 1.0,
        downbeats: (0..bars).map(|k| k as f64 * bar_s).collect(),
        loudness_db: vec![-12.0; bars],
        keys: Vec::new(),
    }
}

fn head(bar_s: f64) -> EndBeats {
    EndBeats {
        bpm: (240.0 / bar_s) as f32,
        confidence: 1.0,
        residual_ms: 5.0,
        downbeat_confidence: 1.0,
        key: None,
        downbeats: (0..9).map(|k| B_FIRST_S + k as f64 * bar_s).collect(),
        loudness_db: vec![-12.0; 8],
    }
}

fn smart(tempo_button: bool) -> Tuning {
    Tuning {
        skip: Some(Style::default()),
        tempo_button,
        ..tuned(Loudness::Off, CROSSFADE_S)
    }
}

/// "a" plays at `AT_S` in a list with "b", which is picked and waits with a crossfade.
fn listed() -> Run {
    let mut run = Run::new();
    run.step(Input::Settings(smart(false)));
    run.step(Input::List {
        songs: vec![song("a"), song("b"), song("c")],
        at: 0,
        how: crate::Start::Cut,
        pause: crate::core::Pause::Keep,
    });
    run.local("a");
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id });
    run.picked("b", Transition::Crossfade(CROSSFADE_S));
    seen(&mut run, AT_S);
    run
}

/// And both songs' bars are known.
fn known() -> Run {
    let mut run = listed();
    analysed(&mut run, grid(BAR_S, 100), head(BAR_S));
    run
}

fn analysed(run: &mut Run, a: SongBeats, b: EndBeats) {
    run.step(Input::Beats(Found::Grid("a".into(), Some(a))));
    run.step(Input::Beats(Found::Head("b".into(), Some(b))));
}

fn seen(run: &mut Run, seconds: f64) {
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds });
}

fn source(run: &Run, track: &str) -> Source {
    let scene = run.scene.as_ref().expect("a scene was set");
    let found = scene.sources.iter().find(|source| source.track.id == track);
    found.expect("the song is in the scene").clone()
}

/// Whether "b" waits for the bar line at `at_s` of "a".
fn on_bar(run: &Run, at_s: f64) -> bool {
    let b = source(run, "b");
    let begins = matches!(&b.begin, Begin::At { at_s: at, .. } if (at - at_s).abs() < 1e-6);
    begins && (b.start_s - B_FIRST_S).abs() < 1e-6 && run.core.skip_waits()
}

/// As a skip went before: "b" alone, at once.
fn cut_to_b(run: &Run) -> bool {
    let scene = run.scene.as_ref().expect("a scene was set");
    let only = scene.sources.len() == 1 && scene.sources[0].track.id == "b";
    only && scene.sources[0].begin == Begin::Now && !run.core.skip_waits()
}

#[test]
fn the_bars_are_asked_once_per_song_and_only_with_smart_mix() {
    let mut run = Run::new();
    run.playing("a");
    let effects = run.picked("b", Transition::Gapless);
    assert!(wanted(&effects).is_empty(), "smart mix is off");

    let effects = run.step(Input::Settings(smart(false)));
    assert_eq!(wanted(&effects), ["grid a", "head b"]);
    let effects = run.picked("b", Transition::Crossfade(CROSSFADE_S));
    assert!(wanted(&effects).is_empty(), "asked again: {effects:?}");
}

fn wanted(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Beats(Wanted::Grid(song)) => Some(format!("grid {}", song.id)),
            Effect::Beats(Wanted::Head(song, _)) => Some(format!("head {}", song.id)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_skip_waits_for_the_next_bar() {
    let mut run = known();

    let effects = run.step(Input::Skip);

    assert!(on_bar(&run, BAR_AHEAD_S), "{:?}", run.scene);
    let (a, b) = (source(&run, "a"), source(&run, "b"));
    assert_eq!(a.ramps[0].side, Side::Outgoing);
    assert_eq!(b.ramps[0].plan.length, 2.0 * BAR_S);
    // Nothing has changed yet for the queue and the history.
    assert_eq!(run.core.playing(None), Some(song("a")));
    let early = |e: &Effect| {
        matches!(
            e,
            Effect::Listen(..) | Effect::Scrobble(..) | Effect::Resume
        )
    };
    assert!(!effects.iter().any(early), "{effects:?}");
    let handover = run.core.upcoming().expect("shown as any transition");
    assert!((handover.path[0].from_s - BAR_AHEAD_S).abs() < 1e-6);

    // The bar comes: b leads, and a is logged as it ends.
    let (from, to) = (a.id, b.id);
    run.engine(EngineEvent::Mixing {
        from: from.clone(),
        to: to.clone(),
        from_s: BAR_AHEAD_S,
    });
    run.engine(EngineEvent::Started { id: to });
    assert!(!run.core.skip_waits());
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert!(run.core.next().is_none(), "what follows b is asked anew");
    let effects = run.engine(EngineEvent::Ended { id: from });
    let logged = |e: &Effect| matches!(e, Effect::Listen(song, _) if song.id == "a");
    assert_eq!(effects.iter().filter(|e| logged(e)).count(), 1);
}

#[test]
fn a_bar_line_too_near_gives_the_one_after() {
    let mut run = known();
    seen(&mut run, 11.8);

    run.step(Input::Skip);

    assert!(on_bar(&run, 14.0), "{:?}", run.scene);
}

/// At double tempo the song runs twice as far while the engine takes the scene.
#[test]
fn the_margin_grows_with_the_tempo() {
    let mut run = known();
    run.step(Input::Settings(smart(true)));
    run.step(Input::Tempo(Tempo::of(200)));
    seen(&mut run, 11.2);

    run.step(Input::Skip);

    assert!(on_bar(&run, 14.0), "{:?}", run.scene);
}

/// The bar ahead is heard later, but rendered already: a mix cannot begin on it.
#[test]
fn a_skip_waits_for_a_bar_not_rendered_yet() {
    let mut run = known();
    run.step(Input::Ahead(BAR_AHEAD_S - AT_S));

    run.step(Input::Skip);

    assert!(on_bar(&run, BAR_AHEAD_S + BAR_S), "{:?}", run.scene);
}

#[test]
fn a_second_skip_goes_at_once() {
    let mut run = known();
    run.step(Input::Skip);

    run.step(Input::Skip);

    assert!(cut_to_b(&run), "{:?}", run.scene);
}

#[test]
fn a_skip_during_the_mix_goes_at_once() {
    let mut run = known();
    run.step(Input::Skip);
    let b = source(&run, "b").id;
    run.engine(EngineEvent::Started { id: b.clone() });
    run.picked("c", Transition::Gapless);
    run.step(Input::Beats(Found::Grid(
        "b".into(),
        Some(grid(BAR_S, 100)),
    )));
    run.step(Input::Beats(Found::Head("c".into(), Some(head(BAR_S)))));
    run.step(Input::Position {
        id: b,
        seconds: 1.0,
    });

    run.step(Input::Skip);

    let scene = run.scene.as_ref().unwrap();
    assert_eq!(scene.sources.len(), 1, "{scene:?}");
    assert_eq!(scene.sources[0].track.id, "c");
    assert_eq!(scene.sources[0].begin, Begin::Now);
}

/// A case's name and what it makes of the listed songs.
type Case = (&'static str, fn(&mut Run));

/// Where the beat does not reach, a skip is what it was.
#[test]
fn without_bars_that_fit_a_skip_cuts_at_once() {
    let cases: [Case; 6] = [
        ("no grid", |run| {
            run.step(Input::Beats(Found::Head("b".into(), Some(head(BAR_S)))));
        }),
        ("no head", |run| {
            run.step(Input::Beats(Found::Grid(
                "a".into(),
                Some(grid(BAR_S, 100)),
            )));
        }),
        ("tempos apart", |run| {
            analysed(run, grid(BAR_S, 100), head(1.6))
        }),
        ("the outro has no bars", |run| {
            analysed(run, grid(BAR_S, 5), head(BAR_S))
        }),
        ("too little left", |run| {
            analysed(run, grid(BAR_S, 8), head(BAR_S))
        }),
        ("smart mix off", |run| {
            analysed(run, grid(BAR_S, 100), head(BAR_S));
            run.step(Input::Settings(tuned(Loudness::Off, CROSSFADE_S)));
        }),
    ];
    for (case, set) in cases {
        let mut run = listed();
        set(&mut run);

        run.step(Input::Skip);

        assert!(cut_to_b(&run), "{case}: {:?}", run.scene);
    }
}

#[test]
fn a_skip_out_of_a_pause_cuts_and_plays() {
    let mut run = known();
    run.step(Input::Paused);

    let effects = run.step(Input::Skip);

    assert!(cut_to_b(&run), "{:?}", run.scene);
    assert!(effects.iter().any(|e| matches!(e, Effect::Resume)));
}

#[test]
fn a_repeated_song_and_the_timers_last_song_are_skipped_at_once() {
    let mut run = known();
    run.step(Input::Edit(Edit::Repeat(Repeat::One)));
    run.picked("a", Transition::Crossfade(CROSSFADE_S));
    run.step(Input::Skip);
    assert!(!run.core.skip_waits());

    let mut run = known();
    run.step(Input::Sleep(Sleep::SongEnd));
    run.picked("b", Transition::Crossfade(CROSSFADE_S));
    run.step(Input::Skip);
    assert!(cut_to_b(&run), "{:?}", run.scene);
}

#[test]
fn under_a_mode_and_while_the_next_is_chosen_nothing_waits() {
    let mut run = known();
    run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 1.0,
    });
    run.step(Input::Skip);
    assert!(!run.core.skip_waits());

    let mut run = Run::new();
    run.step(Input::Settings(smart(false)));
    run.playing("a");
    run.step(Input::Skip);
    assert!(!run.core.skip_waits(), "the radio has not chosen yet");
    run.picked("b", Transition::Crossfade(CROSSFADE_S));
    assert!(cut_to_b(&run), "{:?}", run.scene);
}

/// A plan of the same pick that comes while the skip waits is how b would have come.
#[test]
fn a_pause_calls_the_mix_off_and_the_planned_transition_is_back() {
    let mut run = known();
    run.step(Input::Skip);
    run.picked("b", Transition::Gapless);
    assert!(on_bar(&run, BAR_AHEAD_S), "a late plan replaced the skip");

    run.step(Input::Paused);

    assert!(!run.core.skip_waits());
    let (a, b) = (source(&run, "a"), source(&run, "b"));
    assert_eq!(b.begin, Begin::AfterEnd(a.id));
    assert!(a.ramps.is_empty() && b.ramps.is_empty() && b.start_s == 0.0);
}

#[test]
fn a_seek_and_going_to_the_start_call_the_mix_off() {
    for input in [Input::Sought(50.0), Input::Back { position_s: AT_S }] {
        let mut run = known();
        run.step(Input::Skip);

        run.step(input);

        assert!(!run.core.skip_waits());
        let (a, b) = (source(&run, "a"), source(&run, "b"));
        let crossfade = Begin::BeforeEnd {
            source: a.id,
            seconds: CROSSFADE_S,
        };
        assert_eq!(b.begin, crossfade);
    }
}

#[test]
fn a_jump_wins_over_the_waiting_skip() {
    let mut run = known();
    run.step(Input::Skip);
    let key = run.core.queue().entries()[2].key;

    run.step(Input::Jump(key));
    run.local("c");

    let scene = run.scene.as_ref().unwrap();
    assert_eq!(scene.sources.len(), 1, "{scene:?}");
    assert_eq!(scene.sources[0].track.id, "c");
    assert!(!run.core.skip_waits());
}

/// Another song comes next now: the person asked to move on, so to it, at once.
#[test]
fn an_edit_of_what_comes_next_skips_at_once() {
    let mut run = known();
    run.step(Input::Skip);
    run.step(Input::Edit(Edit::Add {
        songs: vec![song("d")],
        spot: Spot::End,
    }));
    assert!(on_bar(&run, BAR_AHEAD_S), "b is still next");

    let key = run.core.queue().entries()[1].key;
    run.step(Input::Edit(Edit::Remove { key }));
    run.local("c");

    assert!(!run.core.skip_waits());
    let scene = run.scene.as_ref().unwrap();
    assert_eq!(scene.sources.len(), 1, "{scene:?}");
    assert_eq!(scene.sources[0].track.id, "c");
}

#[test]
fn a_next_song_that_will_not_play_passes_the_skip_on() {
    let mut run = known();
    run.step(Input::Skip);
    let b = source(&run, "b").id;

    run.engine(EngineEvent::Failed {
        id: b,
        why: "broken".into(),
    });
    run.picked("c", Transition::Crossfade(CROSSFADE_S));

    let scene = run.scene.as_ref().unwrap();
    assert_eq!(scene.sources.len(), 1, "{scene:?}");
    assert_eq!(scene.sources[0].track.id, "c");
    assert_eq!(scene.sources[0].begin, Begin::Now);
}

#[test]
fn the_sleep_timers_pause_calls_the_mix_off_too() {
    let mut run = known();
    run.step(Input::Skip);

    run.step(Input::Sleep(Sleep::After(Duration::ZERO)));
    run.step(Input::Tick);
    run.step(Input::Paused);

    assert!(!run.core.skip_waits());
}

/// The same songs skipped with and without bars worth nothing: the same effects.
#[test]
fn an_untrusted_grid_changes_nothing() {
    let mut plain = listed();
    let mut unsure = listed();
    unsure.step(Input::Beats(Found::Grid("a".into(), None)));
    unsure.step(Input::Beats(Found::Head("b".into(), None)));

    let told = |run: &mut Run| format!("{:?}", run.step(Input::Skip));

    assert_eq!(told(&mut plain), told(&mut unsure));
    assert!(!matches!(plain.core.next(), Some((_, Made::Here))));
}

/// "b" came in from a faster "a" by the skip mix and leads; "a" is gone.
fn gliding() -> (Run, String) {
    let mut run = listed();
    analysed(&mut run, grid(BAR_S, 100), head(1.9));
    run.step(Input::Skip);
    let (a, b) = (run.id_of("a"), source(&run, "b").id);
    run.engine(EngineEvent::Started { id: b.clone() });
    run.engine(EngineEvent::Ended { id: a });
    (run, b)
}

fn on_way_back(source: &Source) -> bool {
    source.way_back.is_some()
}

#[test]
fn the_way_back_outlives_the_mix_and_a_seek_ends_it() {
    let (mut run, b) = gliding();
    assert!(on_way_back(&run.core.scene[0]), "{:?}", run.core.scene);
    let mixed = run.core.mixed().expect("how b came in");
    let (first, last) = (mixed.path[0], mixed.path[mixed.path.len() - 1]);
    // The path goes on with b's glide; "a" stays where the mix left it.
    assert!(last.t > 3.0 * BAR_S, "{}", last.t);
    assert!((last.from_s - first.from_s - 2.0 * BAR_S).abs() < 0.01);

    run.step(Input::Sought(30.0));

    assert!(!run.core.scene.iter().any(|s| s.id == b && on_way_back(s)));
}

/// The next one comes in at what is heard, not at the own tempo of the song gliding.
#[test]
fn a_skip_on_the_way_back_starts_at_the_tempo_heard() {
    let (mut run, b) = gliding();
    let way = run.core.scene[0].way_back.expect("on its way");
    run.picked("c", Transition::Gapless);
    run.step(Input::Beats(Found::Grid("b".into(), Some(grid(1.9, 100)))));
    run.step(Input::Beats(Found::Head("c".into(), Some(head(1.9)))));
    // 6 s heard since b began: at about 1.9 s a bar of 2 s.
    let at = run.core.scene[0].start_s + way.played(5.0);
    run.step(Input::Position { id: b, seconds: at });

    run.step(Input::Skip);

    assert!(run.core.skip_waits(), "{:?}", run.scene);
    let c = source(&run, "c");
    let Begin::At { at_s, .. } = c.begin else {
        panic!("{:?}", c.begin);
    };
    // What "b" is heard at on average while "c" comes in.
    let begun = way.time_of(at_s - run.core.scene[0].start_s);
    let length = c.ramps[0].plan.length;
    let heard = (way.played(begun + length) - way.played(begun)) / length;
    let speed = f64::from(c.way_back.expect("its way").from);
    assert!((speed - heard).abs() < 0.001, "{speed} and {heard}");
    assert!(speed < 0.97, "{speed}");
    assert!(on_way_back(&source(&run, "b")));
}

/// Stop, the DJ, smart mix off: none leaves a skip waiting, or loses it.
#[test]
fn a_stop_ends_the_wait() {
    let mut run = known();
    run.step(Input::Skip);

    run.step(Input::Stop);

    assert!(!run.core.skip_waits());
}

#[test]
fn smart_mix_off_ends_the_wait_and_the_planned_transition_is_back() {
    let mut run = known();
    run.step(Input::Skip);

    run.step(Input::Settings(tuned(Loudness::Off, CROSSFADE_S)));

    assert!(!run.core.skip_waits());
    let (a, b) = (source(&run, "a"), source(&run, "b"));
    let crossfade = Begin::BeforeEnd {
        source: a.id,
        seconds: CROSSFADE_S,
    };
    assert_eq!(b.begin, crossfade);
}

/// The later wish counts: the song runs out.
#[test]
fn the_sleep_timer_at_the_songs_end_ends_the_wait() {
    let mut run = known();
    run.step(Input::Skip);

    run.step(Input::Sleep(Sleep::SongEnd));

    let scene = run.scene.as_ref().unwrap();
    assert!(!run.core.skip_waits());
    assert_eq!(scene.sources.len(), 1, "{scene:?}");
    assert_eq!(scene.sources[0].track.id, "a");
    assert!(scene.sources[0].ramps.is_empty());
}

#[test]
fn without_an_output_nothing_waits() {
    let lost = || {
        Input::Engine(EngineEvent::DeviceLost {
            why: "gone".into(),
            cause: Loss::Gone,
        })
    };

    let mut run = known();
    run.step(lost());
    run.step(Input::Skip);
    assert!(cut_to_b(&run), "{:?}", run.scene);

    // Lost while it waits: the bar will not come.
    let mut run = known();
    run.step(Input::Skip);
    run.step(lost());
    assert!(cut_to_b(&run), "{:?}", run.scene);

    // Open again: the beat counts again.
    let mut run = known();
    run.step(lost());
    run.step(Input::OutputOpened);
    run.step(Input::Skip);
    assert!(on_bar(&run, BAR_AHEAD_S), "{:?}", run.scene);
}

/// As heard: no plan changes a tempo, and the way back has no step.
fn assert_even(source: &Source) {
    for ramp in &source.ramps {
        let curves = [&ramp.plan.outgoing.speed, &ramp.plan.incoming.speed];
        assert!(curves.into_iter().flatten().all(|&speed| speed == 1.0));
    }
    let way = source.way_back.expect("a way back");
    let even = (0..1000).all(|i| {
        let t = f64::from(i) * 0.05;
        (way.speed(t + 0.05) - way.speed(t)).abs() < 0.001
    });
    assert!(even, "{way:?}");
}

#[test]
fn no_tempo_jumps_over_two_skips() {
    let (mut run, b) = gliding();
    run.picked("c", Transition::Gapless);
    run.step(Input::Beats(Found::Grid("b".into(), Some(grid(1.9, 100)))));
    run.step(Input::Beats(Found::Head("c".into(), Some(head(1.9)))));
    let first = &run.core.scene[0];
    let at = first.start_s + first.way_back.expect("on its way").played(5.0);
    run.step(Input::Position { id: b, seconds: at });

    run.step(Input::Skip);

    for track in ["b", "c"] {
        assert_even(&source(&run, track));
    }
}

/// The guest that waited leaves with the DJ: the skip goes to what comes instead.
#[test]
fn the_dj_off_passes_the_skip_on() {
    let mut set = Set::new(Dj::Often);
    set.run.core.tuning.skip = Some(Style::default());
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("b");
    set.run.picked("x", Transition::Gapless);
    let id = set.run.id_of("b");
    set.step(Input::Position { id, seconds: AT_S });
    set.step(Input::Beats(Found::Grid(
        "b".into(),
        Some(grid(BAR_S, 100)),
    )));
    set.step(Input::Beats(Found::Head("x".into(), Some(head(BAR_S)))));
    set.step(Input::Skip);
    assert!(set.run.core.skip_waits(), "the guest waits for the bar");

    let mut tuning = set.run.core.tuning;
    tuning.dj = Dj::Off;
    set.step(Input::Settings(tuning));

    let queue = set.run.core.queue();
    let playing = queue
        .entries()
        .iter()
        .find(|e| Some(e.key) == queue.playing());
    assert_eq!(playing.expect("playing").song.id, "c");
    assert!(!set.run.core.skip_waits());
}

/// The second of "b" at which its way back from `gliding` is over.
fn back_s(run: &Run, b: &str) -> f64 {
    let scene = run.core.scene.iter().find(|source| source.id == b);
    let source = scene.expect("b");
    let way = source.way_back.expect("on its way");
    source.start_s + way.played(way.end_s())
}

/// A plan of `length` out of "b" from its second `start`, its speed `speed`.
fn end_mix(start: f64, length: f64, speed: f32) -> Transition {
    let mut plan = klang_dsp::Plan::crossfade(length, length);
    plan.start = start;
    plan.outgoing.speed.fill(speed);
    Transition::Plan(plan)
}

/// An end mix never overlaps the way back: it would lie off the beat.
#[test]
fn an_end_mix_starting_in_the_glide_is_a_crossfade() {
    let (mut run, b) = gliding();
    let back = back_s(&run, &b);

    run.picked("c", end_mix(back - 5.0, 20.0, 1.0));

    let c = source(&run, "c");
    let crossfade = Begin::BeforeEnd {
        source: b.clone(),
        seconds: CROSSFADE_S,
    };
    assert_eq!(c.begin, crossfade);
    // The way out of "b" is the crossfade, not the planned mix.
    let b = source(&run, "b");
    let mut out = b.ramps.iter().filter(|r| r.side == Side::Outgoing);
    assert!(out.all(|r| r.plan.length == CROSSFADE_S), "{:?}", b.ramps);
}

#[test]
fn an_end_mix_starting_after_the_glide_stands() {
    let (mut run, b) = gliding();
    let back = back_s(&run, &b);

    run.picked("c", end_mix(back + 5.0, 20.0, 1.0));

    let at = Begin::At {
        source: b,
        at_s: back + 5.0,
    };
    assert_eq!(source(&run, "c").begin, at);
}

/// Skip with an end mix already set: the skip's plan takes its place.
#[test]
fn a_skip_replaces_an_end_mix_already_set() {
    let mut run = known();
    run.picked("b", end_mix(150.0, 20.0, 0.97));

    run.step(Input::Skip);

    assert!(on_bar(&run, BAR_AHEAD_S), "{:?}", run.scene);
    let a = source(&run, "a");
    assert_eq!(a.ramps.len(), 1, "{:?}", a.ramps);
    assert!(a.ramps[0].plan.outgoing.speed.iter().all(|&s| s == 1.0));
}

/// The display counts the end mix's own tempo, also while "b" glides.
#[test]
fn the_path_of_an_end_mix_over_a_glide_counts_its_tempo() {
    let (mut run, _) = gliding();
    run.picked("c", end_mix(100.0, 40.0, 0.95));

    let path = run.core.upcoming().expect("a path").path;

    let last = path[path.len() - 1];
    assert!((last.from_s - 138.0).abs() < 0.05, "{last:?}");
}

/// A mode that takes the song playing over lets its tempo glide on.
#[test]
fn a_mode_taking_the_song_over_keeps_the_glide() {
    let (mut run, b) = gliding();

    run.step(Input::Scene {
        parts: vec![voice("b", 1.0)],
        fade_s: 1.0,
    });

    let part = source(&run, "b");
    assert_eq!(part.id, b);
    assert!(on_way_back(&part), "{:?}", part.ramps);
}
