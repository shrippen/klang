//! The yardstick for beat one: made-up songs whose bar starts are known.
//!
//! ```text
//! step    0 . . . 4 . . . 8 . . . 12 . . .     16 steps a bar of four
//! kick    x               x
//! snare           x               x
//! bass    x               x
//! chord   changes at a bar's start; a crash and a new layer every 8 bars
//! ```
//! It shares a belief with the detection: chords change at a bar's start or just before. Its
//! counts hold for these takes; other seeds gave 2 wrong of 400.

use std::f32::consts::TAU;

use super::{Edge, analyze};
use crate::analysis::DOWNBEAT_MIN;

const RATE: u32 = 11_025;
const SECONDS: f64 = 64.;
const STEPS_PER_BEAT: usize = 4;
const PHRASE_BARS: usize = 8;
/// Takes of each style, each with its own tempo, key, chords and lead-in.
const TAKES: u64 = 6;
/// How far a downbeat may sit from the true one, in seconds.
const TOLERANCE: f64 = 0.06;
/// Semitones above the key's tonic and whether the chord is minor: I IV V vi ii iii.
const DEGREES: [(u8, bool); 6] = [
    (0, false),
    (5, false),
    (7, false),
    (9, true),
    (2, true),
    (4, true),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Truth {
    /// Beat one can be heard: it should be found.
    Heard,
    /// Nothing tells it from another beat, or the bars are not four: never sure.
    Open,
}

/// What a style plays in each bar, as steps of 16.
struct Style {
    name: &'static str,
    truth: Truth,
    beats: usize,
    kick: &'static [usize],
    snare: &'static [usize],
    hat: &'static [usize],
    bass: &'static [usize],
    /// Bars each chord lasts; 0 holds one chord throughout.
    chord_bars: usize,
    /// Steps the chord comes before its bar.
    early: usize,
    /// Crash and a changed layer every phrase.
    phrases: bool,
    /// How late every second eighth is, as a share of an eighth.
    swing: f64,
    /// Tempo at the end over tempo at the start.
    drift: f64,
}

const ROCK: Style = Style {
    name: "rock",
    truth: Truth::Heard,
    beats: 4,
    kick: &[0, 8, 10],
    snare: &[4, 12],
    hat: &[0, 2, 4, 6, 8, 10, 12, 14],
    bass: &[0, 8],
    chord_bars: 1,
    early: 0,
    phrases: true,
    swing: 0.,
    drift: 1.,
};

const STYLES: [Style; 13] = [
    ROCK,
    Style {
        name: "four on the floor",
        kick: &[0, 4, 8, 12],
        bass: &[2, 6, 10, 14],
        ..ROCK
    },
    Style {
        name: "house without snare",
        kick: &[0, 4, 8, 12],
        snare: &[],
        hat: &[2, 6, 10, 14],
        bass: &[0, 3, 6, 10],
        chord_bars: 2,
        ..ROCK
    },
    Style {
        name: "syncopated",
        kick: &[0, 3, 6, 10],
        bass: &[0, 3, 6, 10],
        ..ROCK
    },
    Style {
        name: "bass off beat one",
        bass: &[4, 11],
        ..ROCK
    },
    Style {
        name: "one drop",
        kick: &[8],
        snare: &[8],
        bass: &[0, 6, 10],
        ..ROCK
    },
    Style {
        name: "swing",
        kick: &[0, 8],
        swing: 0.33,
        ..ROCK
    },
    Style {
        name: "drifting tempo",
        drift: 1.03,
        ..ROCK
    },
    Style {
        name: "early chords",
        early: 2,
        ..ROCK
    },
    Style {
        name: "no drums",
        kick: &[],
        snare: &[],
        hat: &[],
        bass: &[0, 4, 8, 12],
        phrases: false,
        ..ROCK
    },
    Style {
        name: "waltz",
        truth: Truth::Open,
        beats: 3,
        kick: &[0],
        snare: &[4, 8],
        hat: &[0, 4, 8],
        bass: &[0],
        ..ROCK
    },
    Style {
        name: "bare pulse",
        truth: Truth::Open,
        kick: &[0, 4, 8, 12],
        snare: &[],
        bass: &[],
        chord_bars: 0,
        phrases: false,
        ..ROCK
    },
    Style {
        name: "backbeat alone",
        truth: Truth::Open,
        kick: &[0, 8],
        bass: &[0, 8],
        chord_bars: 0,
        phrases: false,
        ..ROCK
    },
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// In 0..1.
    fn share(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// In -1..1.
    fn noise(&mut self) -> f32 {
        (self.share() * 2. - 1.) as f32
    }
}

#[derive(Clone, Copy)]
enum Voice {
    Kick,
    Snare,
    Hat,
    Crash,
    /// A note of this many Hz, ringing for this many seconds.
    Bass(f32, f32),
    Pad(f32, f32),
}

fn hz(note: u8) -> f32 {
    440. * 2f32.powf((f32::from(note) - 69.) / 12.)
}

/// `voice` at `at` seconds into `out`.
fn play(out: &mut [f32], rng: &mut Rng, at: f64, gain: f32, voice: Voice) {
    let seconds = match voice {
        Voice::Kick => 0.2,
        Voice::Snare => 0.15,
        Voice::Hat => 0.04,
        Voice::Crash => 1.2,
        Voice::Bass(_, length) | Voice::Pad(_, length) => length,
    };
    let start = (at.max(0.) * f64::from(RATE)) as usize;
    let mut last = 0.;
    for n in 0..(seconds * RATE as f32) as usize {
        let Some(sample) = out.get_mut(start + n) else {
            return;
        };

        let t = n as f32 / RATE as f32;
        let fade = (t / 0.005).min(1.) * ((seconds - t) / 0.02).clamp(0., 1.);
        *sample += gain
            * match voice {
                Voice::Kick => (TAU * (50. + 60. * (-t * 30.).exp()) * t).sin() * (-t * 25.).exp(),
                Voice::Snare => {
                    let body = (TAU * 180. * t).sin() * (-t / 0.03).exp();
                    0.3 * body + rng.noise() * (-t / 0.05).exp()
                }
                Voice::Hat | Voice::Crash => {
                    let white = rng.noise();
                    let bright = (white - last) * 0.5;
                    last = white;
                    let decay = if seconds > 1. { 0.35 } else { 0.012 };
                    bright * (-t / decay).exp()
                }
                Voice::Bass(hz, _) => {
                    let tone = (TAU * hz * t).sin() + 0.4 * (TAU * 2. * hz * t).sin();
                    fade * tone * (-t / 0.6).exp()
                }
                Voice::Pad(hz, _) => {
                    let tone = (TAU * hz * t).sin() + 0.3 * (TAU * 2. * hz * t).sin();
                    fade * tone
                }
            };
    }
}

/// One take of a style: its audio and where its bars truly begin.
struct Take {
    mono: Vec<f32>,
    bars: Vec<f64>,
}

/// When each step sounds, from the first bar on.
struct Clock {
    lead: f64,
    step: f64,
    swing: f64,
    drift: f64,
}

impl Clock {
    fn at(&self, step: usize) -> f64 {
        let plain = step as f64 * self.step;
        // Tempo rising evenly from 1 to `drift` over the song.
        let pushed = (self.drift - 1.) * plain * plain / (2. * SECONDS);
        let late = if step % STEPS_PER_BEAT == 2 {
            self.swing * 2. * self.step
        } else {
            0.
        };
        self.lead + plain - pushed + late
    }
}

/// The chord of each bar: a walk over the degrees that never stays.
fn progression(rng: &mut Rng, bars: usize, each: usize) -> Vec<(u8, bool)> {
    let mut chord = 0;
    (0..bars)
        .map(|bar| {
            if bar > 0 && each > 0 && bar % each == 0 {
                chord = (chord + 1 + rng.next() as usize % (DEGREES.len() - 1)) % DEGREES.len();
            }
            DEGREES[chord]
        })
        .collect()
}

struct Band<'a> {
    style: &'a Style,
    clock: Clock,
    tonic: u8,
    rng: Rng,
    out: Vec<f32>,
}

impl Band<'_> {
    fn drums(&mut self, first: usize, bar: usize) {
        let quiet = self.style.phrases && (bar / PHRASE_BARS) % 2 == 1;
        let hats = if quiet { 0.15 } else { 0.3 };
        let lines = [
            (self.style.kick, Voice::Kick, 0.8),
            (self.style.snare, Voice::Snare, 0.45),
            (self.style.hat, Voice::Hat, hats),
        ];
        for (steps, voice, gain) in lines {
            for &step in steps {
                let loose = 0.85 + 0.3 * self.rng.share() as f32;
                let at = self.clock.at(first + step);
                play(&mut self.out, &mut self.rng, at, gain * loose, voice);
            }
        }
    }

    fn harmony(&mut self, first: usize, bar: usize, chord: (u8, bool), next: (u8, bool)) {
        let per_bar = self.style.beats * STEPS_PER_BEAT;
        let beat = (self.clock.step * STEPS_PER_BEAT as f64) as f32;
        let root = self.tonic + chord.0;
        let early = self.style.early;

        for &step in self.style.bass {
            let note = if step + early >= per_bar {
                self.tonic + next.0
            } else {
                root
            };
            let at = self.clock.at(first + step);
            let voice = Voice::Bass(hz(36 + note % 12), beat);
            play(&mut self.out, &mut self.rng, at, 0.25, voice);
        }

        let third = if chord.1 { 3 } else { 4 };
        let from = self.clock.at(first.saturating_sub(early));
        let length = beat * self.style.beats as f32;
        let gain = if self.style.phrases && (bar / PHRASE_BARS) % 2 == 1 {
            0.07
        } else {
            0.045
        };
        for interval in [0, third, 7] {
            let voice = Voice::Pad(hz(60 + (root + interval) % 12), length);
            play(&mut self.out, &mut self.rng, from, gain, voice);
        }
    }
}

fn take(style: &Style, seed: u64) -> Take {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let bpm = 84. + 60. * rng.share();
    let step = 60. / bpm / STEPS_PER_BEAT as f64;
    // Beats played before the first bar starts: a pickup, or a count the song opens with.
    let pickup = rng.next() as usize % style.beats;
    let lead = 0.1 + pickup as f64 * step * STEPS_PER_BEAT as f64;
    let clock = Clock {
        lead,
        step,
        swing: style.swing,
        drift: style.drift,
    };
    let per_bar = style.beats * STEPS_PER_BEAT;
    let bars = ((SECONDS - lead) / (step * per_bar as f64)) as usize;
    let chords = progression(&mut rng, bars + 1, style.chord_bars);
    let tonic = (rng.next() % 12) as u8;

    let mut band = Band {
        style,
        clock,
        tonic,
        rng,
        out: vec![0.; (SECONDS * f64::from(RATE)) as usize],
    };
    // The pickup: hats leading into the first bar.
    for beat in 0..pickup {
        let at = 0.1 + beat as f64 * step * STEPS_PER_BEAT as f64;
        play(&mut band.out, &mut band.rng, at, 0.3, Voice::Hat);
    }
    let mut starts = Vec::new();
    for bar in 0..bars {
        let first = bar * per_bar;
        starts.push(band.clock.at(first));
        band.drums(first, bar);
        band.harmony(first, bar, chords[bar], chords[bar + 1]);
        if style.phrases && bar % PHRASE_BARS == 0 {
            let at = band.clock.at(first);
            play(&mut band.out, &mut band.rng, at, 0.3, Voice::Crash);
        }
    }

    Take {
        mono: band.out,
        bars: starts,
    }
}

/// `take` with `beats` cut out after `share` of it: a short bar, past which a count of four
/// is off.
fn cut(mut take: Take, style: &Style, share: f64, beats: f64) -> Take {
    let after = take.bars.iter().position(|&bar| bar > SECONDS * share);
    let bar = after.expect("a bar after the slip");
    let gone = beats * (take.bars[bar] - take.bars[bar - 1]) / style.beats as f64;

    let to = take.bars[bar];
    let sample = |at: f64| (at * f64::from(RATE)) as usize;
    take.mono.drain(sample(to - gone)..sample(to));
    for start in &mut take.bars[bar..] {
        *start -= gone;
    }
    take
}

#[derive(Debug, Default)]
struct Score {
    right: usize,
    wrong: usize,
    unsure: usize,
}

/// Counts a take: unsure, or sure and on the true bars or off them.
fn judge(take: &Take, score: &mut Score) {
    let found = analyze(&take.mono, RATE, Edge::Start);
    let Some(found) = found.filter(|b| b.downbeat_confidence >= DOWNBEAT_MIN) else {
        score.unsure += 1;
        return;
    };

    let hits = found
        .downbeats
        .iter()
        .filter(|&&at| take.bars.iter().any(|bar| (bar - at).abs() < TOLERANCE))
        .count();
    if hits * 10 >= found.downbeats.len() * 8 {
        score.right += 1;
    } else {
        score.wrong += 1;
    }
}

/// Every style's takes.
fn measure() -> [(&'static Style, Score); 13] {
    std::thread::scope(|scope| {
        let running = STYLES.each_ref().map(|style| {
            scope.spawn(move || {
                let mut score = Score::default();
                for seed in 0..TAKES {
                    judge(
                        &take(style, seed * 131 + style.name.len() as u64),
                        &mut score,
                    );
                }
                (style, score)
            })
        });
        running.map(|style| style.join().expect("a style"))
    })
}

#[test]
fn sure_means_right() {
    let scores = measure();
    let sum = |truth: Truth, of: fn(&Score) -> usize| {
        let styles = scores.iter().filter(|s| s.0.truth == truth);
        styles.map(|s| of(&s.1)).sum::<usize>()
    };
    let right = sum(Truth::Heard, |s| s.right);
    let wrong = sum(Truth::Heard, |s| s.wrong);
    let guessed = sum(Truth::Open, |s| s.right + s.wrong);
    let table: String = scores
        .iter()
        .map(|(style, score)| format!("\n{:20} {score:?}", style.name))
        .collect();

    assert_eq!(wrong, 0, "sure and wrong{table}");
    assert_eq!(guessed, 0, "sure where nothing tells{table}");
    assert!(right >= MIN_RIGHT, "found only {right}{table}");
}

/// A song whose count slips at `cuts` (share of the song, beats lost there).
struct Slip {
    name: &'static str,
    edge: Edge,
    cuts: &'static [(f64, f64)],
}

const PASSING: &str = "two bars of two";

const SLIPS: [Slip; 6] = [
    Slip {
        name: "near the start, for a head",
        edge: Edge::Start,
        cuts: &[(0.2, 1.)],
    },
    Slip {
        name: "near the end, for a head",
        edge: Edge::Start,
        cuts: &[(0.8, 1.)],
    },
    Slip {
        name: "near the start, for a tail",
        edge: Edge::End,
        cuts: &[(0.2, 1.)],
    },
    Slip {
        name: "near the end, for a tail",
        edge: Edge::End,
        cuts: &[(0.8, 1.)],
    },
    // Right again after the second: both ends agree.
    Slip {
        name: PASSING,
        edge: Edge::Start,
        cuts: &[(0.4, 2.), (0.5, 2.)],
    },
    Slip {
        name: "a beat, later three",
        edge: Edge::Start,
        cuts: &[(0.6, 1.), (0.8, 3.)],
    },
];

/// The takes of `slip` in `style`.
fn slipped<'a>(style: &'a Style, slip: &'a Slip) -> impl Iterator<Item = Take> + 'a {
    (0..SLIPPED).map(move |seed| {
        let whole = take(style, seed * 131 + style.name.len() as u64);
        let cuts = slip.cuts.iter();
        cuts.fold(whole, |take, &(share, beats)| {
            cut(take, style, share, beats)
        })
    })
}

/// Of `take`: `None` when unsure, else how many bar starts it hands out and how many of
/// those are none.
fn handed_out(take: &Take, edge: Edge) -> Option<(usize, usize)> {
    let found = analyze(&take.mono, RATE, edge)?;
    if found.downbeat_confidence < DOWNBEAT_MIN {
        return None;
    }
    let given = found.downbeats.iter().enumerate();
    // The takes name no bar past their last: the count runs on there.
    let end = take.bars.last().map_or(0., |&bar| bar + TOLERANCE);
    let given: Vec<f64> = given
        .filter(|(i, at)| !found.doubted.contains(i) && **at < end)
        .map(|(_, &at)| at)
        .collect();
    let off = |at: &&f64| !take.bars.iter().any(|bar| (bar - **at).abs() < TOLERANCE);
    Some((given.len(), given.iter().filter(off).count()))
}

/// The count of a song may slip anywhere: no bar start it hands out is off.
#[test]
fn a_slip_hands_out_no_wrong_bar() {
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = SLIPS
            .iter()
            .flat_map(|slip| STYLES[..2].iter().map(move |style| (slip, style)))
            .map(|(slip, style)| {
                scope.spawn(move || {
                    let off: Vec<usize> = slipped(style, slip)
                        .filter_map(|take| handed_out(&take, slip.edge))
                        .map(|(_, off)| off)
                        .filter(|&off| off > 0)
                        .collect();
                    (slip, style, off)
                })
            })
            .collect();
        let counts = runs.into_iter().map(|run| run.join().expect("a style"));
        counts
            .filter(|(.., off)| !off.is_empty())
            .map(|(slip, style, off)| {
                format!("\n{}, {}: wrong bars {off:?}", style.name, slip.name)
            })
            .collect()
    });

    assert!(
        wrong.is_empty(),
        "handed out off the count{}",
        wrong.concat()
    );
}

/// A count that slips for a few bars and comes back costs those bars, not the song.
#[test]
fn a_passing_slip_stays_sure() {
    let slip = SLIPS.iter().find(|slip| slip.name == PASSING);
    let slip = slip.expect("the passing slip");
    for take in slipped(&ROCK, slip) {
        let found = handed_out(&take, slip.edge);
        let (given, off) = found.expect("a sure song");

        assert_eq!(off, 0);
        let most = take.bars.len() * 6 / 10;
        assert!(given >= most, "only {given} of {}", take.bars.len());
    }
}

/// A known limit, not a wish: chords that change on beat three sound like bars that start
/// there, and are taken for them. Should this fail, the detection has learned to tell them.
#[test]
fn chords_on_beat_three_mislead() {
    let style = Style {
        name: "chords on three",
        early: 2 * STEPS_PER_BEAT,
        ..ROCK
    };
    let mut score = Score::default();
    for seed in 0..TAKES {
        judge(&take(&style, seed), &mut score);
    }
    assert!(score.wrong > 0, "{score:?}");
}

/// Takes of each style for each slip.
const SLIPPED: u64 = 6;

/// Of the 60 takes whose beat one can be heard, at least this many are found.
const MIN_RIGHT: usize = 55;
