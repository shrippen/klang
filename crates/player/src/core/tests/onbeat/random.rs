//! What a person does around skips and mixes, at random and in the engine's onset window,
//! through core and engine offline. Each song is a tone of its own: the output tells how
//! many sound.
//!
//! ```text
//!  engine  ━━ renders ━━┿━ next begins ━┿━━
//!  core                 ┆  not told yet ┆ told      what is done here meets a scene
//!                       └── the window ─┘           written before the core knew
//! ```

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use klang_engine::{Engine, Event as EngineEvent};
use klang_navidrome::Song;

use super::super::{Effect, Input, Run};
use super::{grid, head, smart};
use crate::core::{Edit, Found, Pause, Repeat, Tempo, Wanted};
use crate::mixer::{Made, Transition};
use crate::{Settings, Start};

/// Low, to render fast.
const RATE: u32 = 8_000;
/// The engine renders whole blocks of these frames.
const BLOCK: usize = 512;
const BLOCK_S: f64 = BLOCK as f64 / RATE as f64;
const SONG_S: u32 = 120;
/// Each song's tone, far enough apart to be told from each other when bent a little.
const TONES_HZ: [f64; 6] = [300.0, 405.0, 547.0, 738.0, 996.0, 1345.0];
/// A tone is looked for this far off too: without a stretcher a tempo bends the pitch.
const BENT: [f64; 5] = [0.94, 0.97, 1.0, 1.03, 1.06];
const AMPLITUDE: f64 = 0.3;
/// A song is heard from a tenth of its level on.
const HEARD: f64 = AMPLITUDE / 10.0;
/// Longer than any mix at any tempo here: two songs beyond it are one too many.
const TWO_MOST_S: f64 = 8.0;
const SILENT_MOST_S: f64 = 0.8;
const CROSSFADE_S: f64 = 6.0;

struct Room {
    run: Run,
    engine: Engine,
    paths: Vec<PathBuf>,
    /// Said by the engine, not yet told to the core.
    held: Vec<EngineEvent>,
    /// The chooser's asks not yet answered: the ask and the song wanted.
    asked: Option<(u64, Option<Song>)>,
    /// The last answer, for a plan that comes late.
    picked: Option<(u64, Song)>,
    smart: bool,
    paused: bool,
    two_s: f64,
    silent_s: f64,
    /// The last two left samples, and the sharpest bend in the output since it was reset.
    last: [f32; 2],
    sharpest: f32,
}

fn number(n: usize) -> Song {
    Song {
        id: n.to_string(),
        duration_s: SONG_S,
        ..Song::default()
    }
}

/// Bars a little apart from song to song, so that there is a tempo to come back from.
fn bar_s(song: &str) -> f64 {
    1.94 + 0.02 * song.parse::<f64>().expect("a number")
}

fn tone(dir: &Path, n: usize) -> PathBuf {
    let path = dir.join(format!("{n}.wav"));
    let step = TAU * TONES_HZ[n] / f64::from(RATE);
    let samples: Vec<u8> = (0..RATE * SONG_S)
        .map(|at| (AMPLITUDE * (step * f64::from(at)).sin() * 32_767.0) as i16)
        .flat_map(i16::to_le_bytes)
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

/// The level of a tone at `hz` in the stereo block `out` (Goertzel).
fn level(out: &[f32], hz: f64) -> f64 {
    let turn = 2.0 * (TAU * hz / f64::from(RATE)).cos();
    let (mut last, mut before) = (0.0, 0.0);
    for frame in out.as_chunks::<2>().0 {
        (last, before) = (f64::from(frame[0]) + turn * last - before, last);
    }
    let power = last * last + before * before - turn * last * before;
    power.max(0.0).sqrt() * 2.0 / (out.len() / 2) as f64
}

impl Room {
    /// The first of a queue that repeats plays, the next one picked and the bars known.
    fn new(dir: &Path) -> Room {
        let mut room = Room {
            run: Run::new(),
            engine: Engine::offline(Settings::default().engine(), RATE),
            paths: (0..TONES_HZ.len()).map(|n| tone(dir, n)).collect(),
            held: Vec::new(),
            asked: None,
            picked: None,
            smart: true,
            paused: false,
            two_s: 0.0,
            silent_s: 0.0,
            last: [0.0; 2],
            sharpest: 0.0,
        };
        room.step(Input::Settings(smart(true)));
        room.step(Input::List {
            songs: (0..TONES_HZ.len()).map(number).collect(),
            at: 0,
            how: Start::Cut,
            pause: Pause::Keep,
        });
        room.step(Input::Edit(Edit::Repeat(Repeat::All)));
        room.play(3.0);
        room
    }

    fn path(&self, song: &str) -> PathBuf {
        self.paths[song.parse::<usize>().expect("a number")].clone()
    }

    /// Steps the core and does what it says, as the runner would.
    fn step(&mut self, input: Input) {
        for effect in self.run.step(input) {
            match effect {
                Effect::Scene(scene) => self.engine.set(scene),
                Effect::Seek(seconds) => self.engine.seek(seconds),
                Effect::Tempo(tempo) => self.engine.set_tempo(tempo.ratio()),
                Effect::Pause => self.engine.pause(),
                Effect::Resume => {
                    self.paused = false;
                    self.engine.resume();
                }
                Effect::Fetch(piece) | Effect::Refetch(piece) => {
                    let path = self.path(piece.id());
                    self.step(Input::Local {
                        piece,
                        path,
                        growing: None,
                    });
                }
                Effect::Ask { ask, queued, .. } => self.asked = Some((ask, queued)),
                Effect::Beats(wanted) => self.analyse(wanted),
                _ => {}
            }
        }
    }

    fn analyse(&mut self, wanted: Wanted) {
        let found = match wanted {
            Wanted::Grid(song) => {
                let bars = grid(bar_s(&song.id), 60);
                Found::Grid(song.id, Some(bars))
            }
            Wanted::Head(song, _) => {
                let bars = head(bar_s(&song.id));
                Found::Head(song.id, Some(bars))
            }
        };
        self.step(Input::Beats(found));
    }

    /// The chooser answers what it was asked.
    fn choose(&mut self, transition: Transition) {
        let Some((ask, queued)) = self.asked.take() else {
            return;
        };
        let song = queued.unwrap_or_else(|| number(0));
        self.picked = Some((ask, song.clone()));
        self.plan(ask, song, transition);
    }

    fn plan(&mut self, ask: u64, song: Song, transition: Transition) {
        self.step(Input::Picked {
            ask,
            path: self.path(&song.id),
            song,
            transition,
            made: Made::Here,
        });
    }

    /// One block out of the engine; the core is not told.
    fn render(&mut self) {
        let out = self.engine.render(BLOCK).expect("offline");
        self.held.extend(self.engine.events().try_iter());
        self.listen(&out);
        // A pause fades out and in.
        if self.paused {
            return;
        }

        let heard = TONES_HZ
            .iter()
            .filter(|&&hz| BENT.iter().any(|bent| level(&out, hz * bent) > HEARD))
            .count();
        let two = if heard > 1 { self.two_s + BLOCK_S } else { 0.0 };
        let silent = if heard == 0 {
            self.silent_s + BLOCK_S
        } else {
            0.0
        };
        (self.two_s, self.silent_s) = (two, silent);
        assert!(
            two < TWO_MOST_S,
            "two songs on and on: {:?}",
            self.run.scene
        );
        assert!(silent <= SILENT_MOST_S, "silence: {:?}", self.run.scene);
    }

    /// A click bends the output sharply: the second difference of the left channel.
    fn listen(&mut self, out: &[f32]) {
        for frame in out.as_chunks::<2>().0 {
            let [before, last] = self.last;
            self.sharpest = self.sharpest.max((frame[0] - 2.0 * last + before).abs());
            self.last = [last, frame[0]];
        }
    }

    /// The core hears what the engine said, and where it is.
    fn tell(&mut self) {
        for event in std::mem::take(&mut self.held) {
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

    fn play(&mut self, seconds: f64) {
        for _ in 0..(seconds / BLOCK_S).ceil() as usize {
            self.render();
            self.tell();
            self.choose(Transition::Crossfade(CROSSFADE_S));
        }
    }

    /// Renders until the engine has begun another song, the core not told; false where
    /// none came within a few seconds.
    fn reach_window(&mut self) -> bool {
        let was = self.engine.status().playing;
        for _ in 0..(5.0 / BLOCK_S) as usize {
            self.render();
            if self.engine.status().playing != was {
                return true;
            }
        }
        false
    }

    fn pause(&mut self) {
        self.paused = true;
        (self.two_s, self.silent_s) = (0.0, 0.0);
        self.step(Input::Paused);
        self.engine.pause();
    }

    fn resume(&mut self) {
        self.paused = false;
        self.step(Input::Resumed);
        self.engine.resume();
    }

    fn seek(&mut self, seconds: f64) {
        self.step(Input::Sought(seconds));
        self.engine.seek(seconds);
    }

    fn back(&mut self) {
        let position_s = self.engine.status().position_s;
        self.step(Input::Back { position_s });
    }

    fn smart_mix(&mut self, on: bool) {
        self.smart = on;
        let mut tuning = smart(true);
        tuning.skip = tuning.skip.filter(|_| on);
        self.step(Input::Settings(tuning));
    }

    /// The same pick planned anew, as a server's plan that comes late.
    fn plan_late(&mut self, transition: Transition) {
        if let Some((ask, song)) = self.picked.clone() {
            self.plan(ask, song, transition);
        }
    }
}

type Deed = fn(&mut Room);

const IN_THE_WINDOW: [(&str, Deed); 5] = [
    ("pause", |room| {
        room.pause();
        room.tell();
        room.resume();
    }),
    ("seek", |room| room.seek(30.0)),
    ("back", Room::back),
    ("smart mix off", |room| room.smart_mix(false)),
    ("a late plan", |room| {
        room.plan_late(Transition::Crossfade(2.0));
    }),
];

/// The engine has begun the next song, the core does not know: nothing done now may leave
/// both at full level.
#[test]
fn what_is_done_as_the_next_song_begins_leaves_one_song() {
    for (what, deed) in IN_THE_WINDOW {
        for percent in [100, 110] {
            let dir = tempfile::tempdir().unwrap();
            let mut room = Room::new(dir.path());
            room.step(Input::Tempo(Tempo::of(percent)));
            room.play(1.0);
            room.step(Input::Skip);
            assert!(room.run.core.skip_waits(), "{what}: the skip did not wait");
            assert!(room.reach_window(), "{what}: nothing began");

            deed(&mut room);
            room.play(20.0);
        }
    }
}

/// A mix at a song's end: the seek takes the song going out from the engine, which the core
/// cannot know yet. The scene it sends then crosses the engine's report.
#[test]
fn a_scene_crossing_the_report_of_a_seek_leaves_one_song() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    room.seek(f64::from(SONG_S) - 8.0);
    room.play(1.0);
    assert!(room.reach_window(), "nothing began");

    room.seek(30.0);
    // The core hears that the next song began, and picks the one after.
    room.tell();
    room.choose(Transition::Crossfade(CROSSFADE_S));
    room.play(20.0);
}

/// Over what the two tones bend by themselves, under what a cut into them does.
const CLICK: f32 = 0.05;

/// The next song is taken back just after it began: the song playing goes on unbroken, at
/// another tempo too, where the stretcher holds some of it.
#[test]
fn taking_the_next_song_back_in_the_window_does_not_click() {
    let deeds: [(&str, Deed); 2] = [IN_THE_WINDOW[0], IN_THE_WINDOW[3]];
    for (what, deed) in deeds {
        for percent in [90, 110] {
            let dir = tempfile::tempdir().unwrap();
            let mut room = Room::new(dir.path());
            room.step(Input::Tempo(Tempo::of(percent)));
            room.play(1.0);
            room.step(Input::Skip);
            assert!(room.reach_window(), "{what}: nothing began");

            room.sharpest = 0.0;
            deed(&mut room);
            room.play(1.0);

            assert!(
                room.sharpest < CLICK,
                "{what} at {percent} %: {}",
                room.sharpest
            );
        }
    }
}

/// "Back" just after the next song began, pressed well into the song before: that one
/// starts over.
#[test]
fn back_in_the_window_starts_the_song_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    room.step(Input::Tempo(Tempo::of(110)));
    room.play(1.0);
    room.step(Input::Skip);
    assert!(room.reach_window(), "nothing began");

    room.step(Input::Back { position_s: 30.0 });
    room.play(2.0);

    let playing = room.engine.status().playing.expect("a song plays");
    assert!(playing.starts_with("0#"), "{playing}");
}

/// A gapless change: the engine has ended the one song and begun the next, the core has
/// read neither, and the same plan comes once more.
#[test]
fn a_scene_crossing_the_end_of_a_gapless_song_leaves_one_song() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    // Before the crossfade already planned would begin.
    room.seek(f64::from(SONG_S) - 10.0);
    room.play(1.0);
    room.plan_late(Transition::Gapless);
    room.play(6.0);
    assert!(room.reach_window(), "nothing began");

    room.plan_late(Transition::Gapless);
    // No song after that is chosen: its scene would end the second one anyway.
    for _ in 0..(12.0 / BLOCK_S) as usize {
        room.render();
        room.tell();
    }
}

/// A linear congruential generator: the same run every time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

// A fixed run, cut short: it finds the source that kept its id. What a seek
// takes out of a mix shows only past deed 300; its own tests cover that.
const SEED: u64 = 355;
const DEEDS: usize = 215;
const CALM_S: f64 = 12.0;

fn deed(room: &mut Room, dice: &mut Dice) {
    let transition = match dice.below(3) {
        0 => Transition::Gapless,
        _ => Transition::Crossfade(2.0 + dice.below(5) as f64),
    };
    match dice.below(12) {
        0..=2 => room.step(Input::Skip),
        3 => room.back(),
        4 => room.seek(dice.below(100) as f64),
        // Near the end, where the songs mix by themselves.
        5 => room.seek(f64::from(SONG_S) - 8.0),
        6 if room.paused => room.resume(),
        6 => room.pause(),
        7 => room.step(Input::Tempo(Tempo::of(90 + 5 * dice.below(5) as u16))),
        8 => room.step(Input::Edit(Edit::Shuffle {
            seed: dice.below(99),
        })),
        9 => room.plan_late(transition),
        10 => room.smart_mix(!room.smart),
        _ => room.choose(transition),
    }
}

#[test]
fn whatever_is_done_one_song_is_left_after_each_mix() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    let mut dice = Dice(SEED);

    for _ in 0..DEEDS {
        // A while in which the engine runs ahead of what the core was told.
        for _ in 0..dice.below(24) {
            room.render();
        }
        // Half of the skips are followed into the window.
        let windowed = room.run.core.skip_waits() && dice.below(2) == 0;
        if windowed && !room.paused {
            room.reach_window();
        }
        deed(&mut room, &mut dice);
        room.tell();
        // Paused, what comes next is waited for a while at most.
        if room.paused && dice.below(3) == 0 {
            room.resume();
        }
        // Now and then nothing is done for longer than a mix: whatever is left is heard.
        if !room.paused && dice.below(5) == 0 {
            room.play(CALM_S);
        }
    }
}
