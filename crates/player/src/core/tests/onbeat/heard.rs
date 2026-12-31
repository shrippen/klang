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
const STEP_S: f64 = 0.05;
/// Seconds of the first song heard before the skip.
const HEARD_S: f64 = 20.3;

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

/// A core and the engine that plays what it decides.
struct Wired {
    run: Run,
    engine: Engine,
    mixed_from_s: Option<f64>,
}

impl Wired {
    fn step(&mut self, input: Input) {
        for effect in self.run.step(input) {
            if let Effect::Scene(scene) = effect {
                self.engine.set(scene);
            }
        }
    }

    fn play(&mut self, seconds: f64) {
        let steps = (seconds / STEP_S).ceil() as usize;
        for _ in 0..steps {
            let frames = (STEP_S * f64::from(RATE)) as usize;
            self.engine.render(frames).expect("offline");
            let events: Vec<EngineEvent> = self.engine.events().try_iter().collect();
            for event in events {
                if let EngineEvent::Mixing { from_s, .. } = &event {
                    self.mixed_from_s = Some(*from_s);
                }
                self.step(Input::Engine(event));
            }
            let status = self.engine.status();
            if let Some(id) = status.playing {
                self.step(Input::Position {
                    id,
                    seconds: status.position_s,
                });
            }
        }
    }
}

#[test]
fn the_bar_lines_of_both_songs_meet_where_the_skip_mixes() {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(Path::new(WORLD), dir.path()).unwrap();
    let mixer = Mixer::new(library.clone(), dir.path());
    let settings = Settings::default();
    let (a, b) = pair(&library);
    let grid = library.grid(&a).unwrap().expect("bars of a");
    let (path_a, path_b) = (library.fetch(&a).unwrap(), library.fetch(&b).unwrap());
    let head = mixer.head(&b, &path_b).expect("bars of b");

    let mut wired = Wired {
        run: Run::new(),
        engine: Engine::offline(settings.engine(), RATE),
        mixed_from_s: None,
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
    wired.play(STEP_S);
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
    wired.play(HEARD_S);

    let pressed_s = wired.engine.status().position_s;
    wired.step(Input::Skip);
    assert!(wired.run.core.skip_waits(), "the skip did not wait");
    wired.play(4.0);

    let from_s = wired.mixed_from_s.expect("the mix began");
    let scene = wired.run.scene.as_ref().unwrap();
    let mut sources = scene.sources.iter();
    let next = sources.find(|source| source.track.id == b.id);
    // Where the engine really entered the next song.
    let entry = next.expect("the next song is in the scene").start_s;
    let (late_a, late_b) = (off_bar(&a, from_s), off_bar(&b, entry));
    // The next bar line at least half a second on.
    let waited = from_s - pressed_s;
    assert!(
        waited > 0.45 && waited < 3.0,
        "pressed at {pressed_s}, mixed at {from_s}"
    );
    assert!(
        (late_a - late_b).abs() <= ON_BEAT_S,
        "a is {late_a} s off its bar, b {late_b} s"
    );
}
