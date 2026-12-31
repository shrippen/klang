//! A seek while a mix is under way: the song leading out leaves, in the engine and here.
//!
//! ```text
//!  a ━━━━━╲___  ┆ seek in b
//!  b      ╱━━━━━┆━━━▶        a never comes back
//! ```

use std::path::{Path, PathBuf};

use klang_engine::{Config, Engine, Event as EngineEvent};
use klang_navidrome::Scrobble;

use super::super::{Effect, Input, Run, song};
use crate::Start;
use crate::core::Piece;
use crate::mixer::{Made, Transition};

/// The two ways a person jumps within the song.
fn jumps() -> [Input; 2] {
    [Input::Sought(30.0), Input::Back { position_s: 30.0 }]
}

/// "a" leads out, "b" came in: the engine has said both began.
fn mixing() -> (Run, String) {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a.clone(),
        seconds: 150.0,
    });
    run.picked("b", Transition::Crossfade(8.0));
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b });
    (run, a)
}

fn carries(run: &Run, id: &str) -> bool {
    run.core.scene.iter().any(|source| source.id == id)
}

#[test]
fn a_jump_mid_mix_leaves_the_song_leading_out_behind() {
    for jump in jumps() {
        let (mut run, a) = mixing();

        run.step(jump);

        assert!(!carries(&run, &a), "{:?}", run.core.scene);
        let b = &run.core.scene[0];
        assert!(b.ramps.is_empty(), "b comes in no more: {:?}", b.ramps);

        // A plan arriving late, then another queue: neither brings it back.
        run.picked("c", Transition::Crossfade(8.0));
        assert!(!carries(&run, &a), "{:?}", run.scene);
    }
}

#[test]
fn the_song_a_seek_left_behind_is_counted_once() {
    let (mut run, a) = mixing();
    let mut effects = run.step(Input::Sought(30.0));

    effects.extend(run.engine(EngineEvent::Ended { id: a }));

    let played = effects
        .iter()
        .filter(|effect| matches!(effect, Effect::Scrobble(_, Scrobble::Played)));
    assert_eq!(played.count(), 1);
}

/// Only waiting yet: the mix stays as planned.
#[test]
fn a_seek_before_the_mix_keeps_both_songs() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(8.0));

    run.step(Input::Sought(30.0));

    let (a, b) = (run.id_of("a"), run.id_of("b"));
    assert!(carries(&run, &a) && carries(&run, &b));
}

const RATE: u32 = 48_000;
const SONG_S: u32 = 40;

/// A quiet tone of `SONG_S` seconds.
fn tone(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    let samples: Vec<u8> = (0..RATE * SONG_S)
        .flat_map(|n| ((3000.0 * (n as f32 * 0.13).sin()) as i16).to_le_bytes())
        .collect();
    let bytes = samples.len() as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.extend(samples);
    std::fs::write(&path, wav).unwrap();
    path
}

/// The core with an engine without a device, carried between them as the runner does.
struct Heard {
    run: Run,
    engine: Engine,
    told: Vec<EngineEvent>,
}

impl Heard {
    fn step(&mut self, input: Input) {
        let jump = match input {
            Input::Sought(seconds) => Some(seconds),
            _ => None,
        };
        for effect in self.run.step(input) {
            match effect {
                Effect::Scene(scene) => self.engine.set(scene),
                Effect::Seek(seconds) => self.engine.seek(seconds),
                _ => {}
            }
        }
        // As `Runner::transport`: the core first, then the engine.
        if let Some(seconds) = jump {
            self.engine.seek(seconds);
        }
    }

    fn render(&mut self, seconds: f64) {
        for _ in 0..(seconds * 10.0) as usize {
            self.engine.render(RATE as usize / 10).expect("offline");
            let events: Vec<EngineEvent> = self.engine.events().try_iter().collect();
            for event in events {
                self.told.push(event.clone());
                self.step(Input::Engine(event));
            }
        }
    }

    fn pick(&mut self, id: &str, path: PathBuf, transition: Transition) {
        let ask = *self.run.asks.last().expect("the chooser was asked");
        self.step(Input::Picked {
            ask,
            song: song(id),
            path,
            transition,
            made: Made::Here,
        });
    }
}

#[test]
fn heard_offline_the_song_left_behind_stays_silent() {
    for jump in jumps() {
        let dir = tempfile::tempdir().unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| tone(dir.path(), name));
        let mut heard = Heard {
            run: Run::new(),
            engine: Engine::offline(Config::default(), RATE),
            told: Vec::new(),
        };
        heard.step(Input::Start {
            song: song("a"),
            how: Start::Cut,
        });
        heard.step(Input::Local {
            piece: Piece::Song(song("a")),
            path: a,
            growing: None,
        });
        heard.render(0.5);
        let id = heard.run.id_of("a");
        heard.pick("b", b, Transition::Crossfade(8.0));
        // Just before the mix, and into it.
        heard.step(Input::Sought(31.0));
        heard.render(3.0);
        assert!(heard.engine.status().mixing.is_some(), "no mix under way");

        heard.step(jump);
        heard.render(0.2);
        heard.told.clear();
        heard.pick("c", c, Transition::Crossfade(2.0));
        heard.render(8.0);

        let again = EngineEvent::Started { id };
        assert!(!heard.told.contains(&again), "a began again");
    }
}
