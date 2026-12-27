//! What leaving a mode brings, told by `rests` and done by `give_way`: every short way
//! through the modes, and that both agree.

use super::super::Want;
use super::*;

const FADE_S: f32 = 1.5;
/// Steps of the longest way tried.
const LONGEST: usize = 5;

/// What a person or a file does on the way.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Do {
    /// "a" is put on and heard.
    Play,
    /// "b" is tapped; its file is not there yet.
    Tap,
    /// Its file comes.
    TapLocal,
    /// The queue of the last run, silent.
    Restore,
    Pause,
    Resume,
    Stop,
    Ambience,
    AmbienceLocal,
    Voices,
    VoicesLocal,
    SongEnds,
}

const ALL: [Do; 12] = [
    Do::Play,
    Do::Tap,
    Do::TapLocal,
    Do::Restore,
    Do::Pause,
    Do::Resume,
    Do::Stop,
    Do::Ambience,
    Do::AmbienceLocal,
    Do::Voices,
    Do::VoicesLocal,
    Do::SongEnds,
];
const FIRE: &str = "ambience:feuer";
const VOICE: &str = "v";

/// A run that knows whether the engine is paused.
struct Way {
    run: Run,
    engine_paused: bool,
    /// The music was paused as the first mode opened, and nobody pressed play since.
    asleep: bool,
}

impl Way {
    fn new() -> Way {
        Way {
            run: Run::new(),
            engine_paused: false,
            asleep: false,
        }
    }

    fn step(&mut self, input: Input) {
        match &input {
            Input::Paused => self.engine_paused = true,
            Input::Resumed => self.engine_paused = false,
            _ => {}
        }
        for effect in self.run.step(input) {
            match effect {
                Effect::Pause => self.engine_paused = true,
                Effect::Resume => self.engine_paused = false,
                _ => {}
            }
        }
    }

    fn local(&mut self, id: &str) {
        self.step(Input::Local {
            song: song(id),
            path: path(id),
            growing: None,
        });
    }

    fn list(&mut self, id: &str) {
        self.step(Input::List {
            songs: vec![song(id)],
            at: 0,
            how: Start::Cut,
            pause: super::super::Pause::End,
        });
    }

    fn take(&mut self, one: Do) {
        match one {
            Do::Play => {
                self.list("a");
                self.local("a");
                self.begin();
            }
            Do::Tap => self.list("b"),
            Do::TapLocal => {
                self.local("b");
                self.begin();
            }
            Do::Restore => {
                let mut before = Run::new();
                before.playing("a");
                self.step(Input::Restore(before.core.kept()));
            }
            Do::Pause => self.step(Input::Paused),
            Do::Resume => {
                self.asleep = false;
                self.step(Input::Resumed);
            }
            Do::Stop => self.step(Input::Stop),
            Do::Ambience => {
                self.enter();
                self.step(Input::Ambience {
                    mode: "feuer".into(),
                    fade_s: FADE_S,
                });
            }
            Do::AmbienceLocal => self.local(FIRE),
            Do::Voices => {
                self.enter();
                self.step(Input::Scene {
                    parts: vec![voice(VOICE, 1.0)],
                    fade_s: FADE_S,
                });
            }
            Do::VoicesLocal => self.local(VOICE),
            Do::SongEnds => {
                if let Some(id) = self.songs().first().cloned() {
                    self.step(Input::Engine(EngineEvent::Ended { id }));
                }
            }
        }
    }

    /// A mode is opened: from mode to mode the music is as before the first.
    fn enter(&mut self) {
        if !self.in_mode() {
            self.asleep = self.engine_paused;
        }
    }

    fn in_mode(&self) -> bool {
        matches!(self.run.core.want, Want::Scene { .. })
    }

    /// The engine starts what was placed.
    fn begin(&mut self) {
        for id in self.songs() {
            self.step(Input::Engine(EngineEvent::Started { id }));
        }
    }

    /// The source ids of the queue's songs in the scene.
    fn songs(&self) -> Vec<String> {
        let Some(scene) = &self.run.scene else {
            return Vec::new();
        };
        let song = |id: &&str| *id != FIRE && *id != VOICE;
        let sources = scene.sources.iter();
        sources
            .filter(|source| song(&source.track.id.as_str()))
            .map(|source| source.id.clone())
            .collect()
    }

    /// The mode is left, and everything asked for since arrives.
    fn leave(&mut self) {
        self.step(Input::ToQueue { fade_s: FADE_S });
        for id in ["a", "b", FIRE, VOICE] {
            self.local(id);
        }
        // The chooser finds something too.
        if let Some(&ask) = self.run.asks.last() {
            self.step(Input::Picked {
                ask,
                song: song("c"),
                path: path("c"),
                transition: Transition::Gapless,
                made: Made::Here,
            });
        }
    }
}

/// Every way of up to `LONGEST` steps.
fn ways() -> impl Iterator<Item = Vec<Do>> {
    (1..=LONGEST as u32).flat_map(|steps| {
        (0..ALL.len().pow(steps)).map(move |number| {
            let digit = |place: u32| number / ALL.len().pow(place) % ALL.len();
            (0..steps).map(|place| ALL[digit(place)]).collect()
        })
    })
}

#[test]
fn what_is_told_of_leaving_is_what_leaving_brings() {
    let mut wrong: Vec<String> = Vec::new();
    let mut tried = 0;

    for steps in ways() {
        let mut way = Way::new();
        for one in &steps {
            way.take(*one);
        }
        if !way.in_mode() {
            continue;
        }
        tried += 1;

        let rests = way.run.core.rests();
        way.leave();
        let comes = !way.songs().is_empty();
        let heard = comes && !way.engine_paused;
        // A pause made in the mode is the person's: its song comes back held.
        let expected = !(heard || comes && !way.asleep);
        if rests != expected {
            wrong.push(format!(
                "{steps:?}: rests {rests}, songs {comes}, heard {heard}"
            ));
        }
    }

    assert!(tried > 1000, "only {tried} ways end in a mode");
    let first: Vec<&String> = wrong.iter().take(12).collect();
    assert!(
        wrong.is_empty(),
        "{} of {tried} wrong: {first:#?}",
        wrong.len()
    );
}
