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
    Skip,
}

const ALL: [Do; 13] = [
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
    Do::Skip,
];
const FIRE: &str = "ambience:feuer";
const VOICE: &str = "v";

/// A run that knows whether the engine is paused.
struct Way {
    run: Run,
    engine_paused: bool,
    /// The music was paused as the first mode opened, or a mode's sound ended a pause since;
    /// nobody pressed play after that.
    asleep: bool,
    /// Nothing played as the first mode opened, and nothing was asked for since.
    quiet: bool,
    /// Something was asked for that has not come yet.
    asked: bool,
}

impl Way {
    fn new() -> Way {
        Way {
            run: Run::new(),
            engine_paused: false,
            asleep: false,
            quiet: false,
            asked: false,
        }
    }

    fn step(&mut self, input: Input) {
        match &input {
            Input::Paused => self.engine_paused = true,
            Input::Resumed => self.engine_paused = false,
            _ => {}
        }
        let mode = self.in_mode();
        for effect in self.run.step(input) {
            match effect {
                // As the runner does: the core hears of it.
                Effect::Pause => self.step(Input::Paused),
                Effect::Resume => {
                    self.asleep |= self.engine_paused && mode && self.in_mode() && !self.quiet;
                    self.engine_paused = false;
                }
                _ => {}
            }
        }
        self.asked &= self.songs().is_empty();
    }

    fn local(&mut self, id: &str) {
        self.step(Input::Local {
            piece: Piece::Song(song(id)),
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

    /// Notes whether `one` asks for a song of the queue.
    fn wish(&mut self, one: Do) {
        // Resumed while the mode's own voices sound, it is them that go on. Not once a mode
        // with an ambience follows: over it the queue comes back.
        let back = self.run.core.ambient().is_some() && self.run.core.queue().waits().is_some();
        let voices = one == Do::Resume && self.quiet && self.sounds(VOICE) && !back;
        // Without a queue there is nothing to resume.
        let empty = one == Do::Resume && self.run.core.queue().entries().is_empty();
        if matches!(one, Do::Play | Do::Tap | Do::Resume | Do::Skip) && !voices && !empty {
            self.asked = true;
            self.quiet = false;
        }
    }

    fn take(&mut self, one: Do) {
        self.wish(one);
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
            Do::Stop => {
                self.asked = false;
                self.step(Input::Stop);
            }
            Do::Skip => self.step(Input::Skip),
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
                    self.asked = true;
                    self.quiet = false;
                    self.step(Input::Engine(EngineEvent::Ended { id }));
                }
            }
        }
    }

    /// A mode is opened: from mode to mode the music is as before the first.
    fn enter(&mut self) {
        if !self.in_mode() {
            self.quiet = self.songs().is_empty() && !self.asked;
            self.asleep = self.engine_paused && !self.quiet;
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

    fn sounds(&self, track: &str) -> bool {
        let scene = self.run.scene.as_ref();
        scene.is_some_and(|scene| scene.sources.iter().any(|source| source.track.id == track))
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

/// Paused in one mode, the next one's sound ends the pause: the music counts as paused before
/// it, so the mode after that sounds too instead of falling silent.
#[test]
fn a_pause_ended_by_a_modes_sound_is_one_before_the_mode() {
    let mut way = Way::new();
    for one in [
        Do::Play,
        Do::Voices,
        Do::VoicesLocal,
        Do::Pause,
        Do::Ambience,
        Do::AmbienceLocal,
    ] {
        way.take(one);
    }

    assert!(!way.engine_paused);
    assert!(way.run.core.rests());
}

/// Silent before the mode, paused in it, and the next mode's sound ends that pause: the queue
/// stays silent, it does not come back held.
#[test]
fn a_silent_queue_stays_silent_after_a_pause_in_a_mode() {
    let mut way = Way::new();
    for one in [
        Do::Restore,
        Do::Voices,
        Do::VoicesLocal,
        Do::Pause,
        Do::Ambience,
        Do::AmbienceLocal,
    ] {
        way.take(one);
    }
    way.leave();

    assert_eq!(way.songs(), Vec::<String>::new());
    assert!(!way.engine_paused);
}

/// The songs after `steps`, in a run whose scene sounded and was stopped, and the mode left.
fn after_a_stopped_scene(steps: &[Do]) -> Vec<String> {
    let mut way = Way::new();
    let before = [Do::Restore, Do::Voices, Do::VoicesLocal, Do::Stop];
    for one in before.iter().chain(steps) {
        way.take(*one);
    }
    way.leave();
    way.songs()
}

/// A stop ends the scene's parts: a later mode takes them neither for sounding nor broken.
#[test]
fn a_stopped_scene_does_not_wake_the_queue_in_the_next_mode() {
    let songs = after_a_stopped_scene(&[Do::Ambience, Do::Resume]);
    assert_eq!(songs, Vec::<String>::new());
}

#[test]
fn nor_does_the_mode_after_that_one() {
    let songs = after_a_stopped_scene(&[Do::Ambience, Do::Resume, Do::Voices]);
    assert_eq!(songs, Vec::<String>::new());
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
        let quiet = way.quiet;
        way.leave();
        let comes = !way.songs().is_empty();
        let heard = comes && !way.engine_paused;
        // A pause made in the mode is the person's: its song comes back held.
        let expected = !(heard || comes && !way.asleep);
        // What was silent before the mode does not start by itself.
        if rests != expected || quiet && heard {
            wrong.push(format!(
                "{steps:?}: rests {rests}, songs {comes}, heard {heard}, quiet {quiet}"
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
