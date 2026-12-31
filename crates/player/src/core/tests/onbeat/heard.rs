//! A skip on the beat through core and engine, offline, on two songs of the demo library:
//! their real analysed bars, and where the engine really starts the mix.
//!
//! The demo's songs have a beat every 60 / bpm seconds from 0, so their bars are known.

use std::path::Path;

use klang_engine::{Engine, Event as EngineEvent};
use klang_navidrome::Song;

use super::super::{CROSSFADE_S, Effect, Input, Loudness, Run, tuned};
use crate::core::{Found, Pause, Piece, Tuning};
use crate::mixer::{Made, Mixer, Transition};
use crate::{Library, Settings, Start};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const RATE: u32 = 44_100;
/// How far the bar lines of both songs may lie apart where the mix starts.
const ON_BEAT_S: f64 = 0.02;
/// Seconds of the first song heard before the skip.
const HEARD_S: f64 = 20.3;
/// What the tempo may change from one bar to the next, as heard, with what a block's
/// rounding adds.
const MOST_PER_BAR: f64 = 0.0045;
const EVEN: f64 = 0.0005;
/// Between two blocks: a frame's rounding at most, far under a jump of 1 %.
const MOST_PER_BLOCK: f64 = 0.005;

/// Two songs of the album with "Kran 14": close tempos.
fn pair(library: &Library) -> (Song, Song) {
    let found = library.search("Kran 14", 1).expect("the demo answers");
    let (_, songs) = library.album(&found.songs[0].album_id).expect("the album");
    (songs[0].clone(), songs[1].clone())
}

/// How far `second` lies from a bar line of `song`.
fn off_bar(song: &Song, second: f64) -> f64 {
    let bar = 240.0 / f64::from(song.bpm.expect("the demo gives a tempo"));
    second - (second / bar).round() * bar
}

/// The engine renders whole blocks of these frames.
const BLOCK: usize = 512;

/// A core and the engine that plays what it decides.
struct Wired {
    run: Run,
    engine: Engine,
    /// Frames rendered: the first song, at its own tempo, is this far.
    frames: usize,
    mixed_from_s: Option<f64>,
    /// The playing source, where it was and how fast it ran over the last block.
    ran: Option<(String, f64, Option<f64>)>,
}

impl Wired {
    fn step(&mut self, input: Input) {
        for effect in self.run.step(input) {
            if let Effect::Scene(scene) = effect {
                self.engine.set(scene);
            }
        }
    }

    fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(RATE)
    }

    /// Renders one block and tells the core; where the newest song is.
    fn block(&mut self) -> f64 {
        self.engine.render(BLOCK).expect("offline");
        self.frames += BLOCK;
        let events: Vec<EngineEvent> = self.engine.events().try_iter().collect();
        for event in events {
            if let EngineEvent::Mixing { from_s, .. } = &event {
                self.mixed_from_s = Some(*from_s);
            }
            self.step(Input::Engine(event));
        }
        let status = self.engine.status();
        if let Some(id) = status.playing {
            self.even(&id, status.position_s);
            self.step(Input::Position {
                id,
                seconds: status.position_s,
            });
        }
        status.position_s
    }

    /// The tempo of the song heard never jumps from one block to the next.
    fn even(&mut self, id: &str, position: f64) {
        let block_s = BLOCK as f64 / f64::from(RATE);
        let before = self.ran.take().filter(|(was, ..)| was == id);
        let speed = before.as_ref().map(|(_, at, _)| (position - at) / block_s);
        if let (Some((.., Some(last))), Some(now)) = (before, speed) {
            assert!((now - last).abs() < MOST_PER_BLOCK, "{last} to {now}");
        }
        self.ran = Some((id.to_string(), position, speed));
    }

    fn play_to(&mut self, seconds: f64) -> f64 {
        let mut position = self.engine.status().position_s;
        while self.seconds() < seconds {
            position = self.block();
        }
        position
    }
}

/// The first song plays `HEARD_S`, with the second one picked and the bars of both known.
fn listed(dir: &Path) -> (Wired, Song, Song) {
    let library = Library::demo(Path::new(WORLD), dir).unwrap();
    let mixer = Mixer::new(library.clone(), dir);
    let settings = Settings::default();
    let (a, b) = pair(&library);
    let grid = library.grid(&a).unwrap().expect("bars of a");
    let (path_a, path_b) = (library.fetch(&a).unwrap(), library.fetch(&b).unwrap());
    let head = mixer.head(&b, &path_b).expect("bars of b");

    let mut wired = Wired {
        run: Run::new(),
        engine: Engine::offline(settings.engine(), RATE),
        frames: 0,
        mixed_from_s: None,
        ran: None,
    };
    wired.step(Input::Settings(Tuning {
        skip: Some(settings.mix.style),
        ..tuned(Loudness::Off, CROSSFADE_S)
    }));
    wired.step(Input::List {
        songs: vec![a.clone(), b.clone()],
        at: 0,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    wired.step(Input::Local {
        piece: Piece::Song(a.clone()),
        path: path_a,
        growing: None,
    });
    wired.block();
    let ask = *wired.run.asks.last().expect("asked what follows");
    wired.step(Input::Picked {
        ask,
        song: b.clone(),
        path: path_b,
        transition: Transition::Crossfade(CROSSFADE_S),
        made: Made::Here,
    });
    wired.step(Input::Beats(Found::Grid(a.id.clone(), Some(grid))));
    wired.step(Input::Beats(Found::Head(b.id.clone(), Some(head))));
    wired.play_to(HEARD_S);
    (wired, a, b)
}

/// Both songs keep a beat from 0: the first at its own tempo, the second brought to it.
/// Every bar line of the mix lies on both, and the second then glides back to its own.
#[test]
fn the_bar_lines_of_both_songs_meet_over_the_whole_skip_mix() {
    let dir = tempfile::tempdir().unwrap();
    let (mut wired, a, b) = listed(dir.path());
    let pressed_s = wired.engine.status().position_s;
    assert!(
        (pressed_s - wired.seconds()).abs() < ON_BEAT_S,
        "a runs at its own tempo"
    );

    wired.step(Input::Skip);
    assert!(wired.run.core.skip_waits(), "the skip did not wait");
    while wired.mixed_from_s.is_none() {
        wired.block();
    }

    // The next bar line at least half a second on.
    let from_s = wired.mixed_from_s.expect("the mix began");
    let waited = from_s - pressed_s;
    assert!(waited > 0.45 && waited < 3.0, "{pressed_s} to {from_s}");
    assert!(off_bar(&a, from_s).abs() <= ON_BEAT_S, "{from_s}");

    // The mix is two bars: its start, middle and end.
    let bar_s = 240.0 / f64::from(a.bpm.unwrap());
    for bar in 0..=2 {
        let line = from_s + f64::from(bar) * bar_s;
        // To just past the line, then back by what the block ran over.
        let at_b = wired.play_to(line);
        let over = wired.seconds() - line;
        let b_on_line = at_b - over * f64::from(a.bpm.unwrap()) / f64::from(b.bpm.unwrap());
        let late = off_bar(&b, b_on_line);
        assert!(late.abs() <= ON_BEAT_S, "bar {bar}: b is {late} s off");
    }

    // After the mix: back to its own tempo, a little each bar.
    let ratio = f64::from(a.bpm.unwrap()) / f64::from(b.bpm.unwrap());
    let mut speed = ratio;
    let mut last = wired.play_to(wired.seconds());
    for bar in 0..12 {
        let from = wired.seconds();
        let position = wired.play_to(from + bar_s);
        let now = (position - last) / (wired.seconds() - from);
        last = position;
        let step = now - speed;
        assert!(step.abs() <= MOST_PER_BAR, "bar {bar}: {speed} to {now}");
        assert!(
            step * (1.0 - ratio).signum() > -EVEN,
            "bar {bar}: {now} turns back"
        );
        speed = now;
    }
    assert!((speed - 1.0).abs() < EVEN, "{speed}");
}
