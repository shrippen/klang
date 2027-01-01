//! The musical key of an excerpt, and whether two keys mix.
//!
//! ```text
//! pcm -> beat::chroma (12 pitch classes)
//!     -> correlate with the Temperley/Kostka-Payne profiles in all 24 keys -> best
//! ```
//! Keys mix when they sit next to each other on the Camelot wheel: the same
//! key, its relative major or minor, or one fifth up or down.

use crate::beat::{PITCH_CLASSES, chroma};
use serde::{Deserialize, Serialize};

/// A weaker fit than this to every profile leaves the key unknown. Measured with these
/// profiles (issue #359): drums stay below 0.4; of 320 excerpts of noise, twelve-tone
/// runs and clusters 59 reach it (127 with the former profiles), nearly all of the gain
/// from white noise, while twelve-tone runs reach it more often than before. On real
/// recordings it names a key somewhat less often for solo guitar (77 % of the ends
/// against 82), more often for voice and piano (100 against 97).
const MIN_FIT: f32 = 0.6;
/// How often each pitch class sounds in a major and a minor key, the tonic first
/// (Temperley's counts of the Kostka-Payne corpus). Values as in music21's
/// `TemperleyKostkaPayne` and essentia's `temperley2005`. They take a long
/// dominant for the tonic less often than the Krumhansl-Kessler ratings before.
const MAJOR_PROFILE: [f32; PITCH_CLASSES] = [
    0.748, 0.060, 0.488, 0.082, 0.670, 0.460, 0.096, 0.715, 0.104, 0.366, 0.057, 0.400,
];
const MINOR_PROFILE: [f32; PITCH_CLASSES] = [
    0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.133, 0.330,
];
/// Semitones from a minor key's tonic to its relative major's.
const RELATIVE_MAJOR: u8 = 3;
/// Semitones in a fifth; seven of them walk the circle of fifths.
const FIFTH: u8 = 7;
/// Camelot number of C major, the wheel's origin.
const CAMELOT_C: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// Pitch class of the tonic, 0 for C.
    pub tonic: u8,
    pub mode: Mode,
}

impl Key {
    /// The Camelot number, 1..=12: C major and A minor are 8.
    fn camelot(self) -> u8 {
        let major = match self.mode {
            Mode::Major => self.tonic,
            Mode::Minor => (self.tonic + RELATIVE_MAJOR) % PITCH_CLASSES as u8,
        };
        let fifths = major * FIFTH % PITCH_CLASSES as u8;
        (fifths + CAMELOT_C - 1) % PITCH_CLASSES as u8 + 1
    }

    /// The key `semitones` higher.
    pub(crate) fn raised(self, semitones: i8) -> Key {
        let classes = PITCH_CLASSES as i8;
        let tonic = (self.tonic as i8 + semitones).rem_euclid(classes) as u8;
        Key { tonic, ..self }
    }

    /// The semitone to move a song in this key by so that it mixes with one in `playing`.
    /// `None` where it mixes as it is, or a semitone does not help. Up where both do (the
    /// two a tritone apart): the way back then falls, which draws less attention than a
    /// rising pitch.
    pub(crate) fn shift_onto(self, playing: Key) -> Option<i8> {
        if self.mixes_with(playing) {
            return None;
        }
        [1, -1]
            .into_iter()
            .find(|&by| self.raised(by).mixes_with(playing))
    }

    /// Whether the two sit next to each other on the Camelot wheel.
    pub fn mixes_with(self, other: Key) -> bool {
        let (a, b) = (self.camelot(), other.camelot());
        if self.mode != other.mode {
            return a == b;
        }
        let apart = a.abs_diff(b);
        apart <= 1 || apart == PITCH_CLASSES as u8 - 1
    }
}

/// Pearson correlation of `chroma` with `profile` rotated to `tonic`.
fn fit(chroma: &[f32; PITCH_CLASSES], profile: &[f32; PITCH_CLASSES], tonic: usize) -> f32 {
    let mean = |values: &mut dyn Iterator<Item = f32>| values.sum::<f32>() / PITCH_CLASSES as f32;
    let chroma_mean = mean(&mut chroma.iter().copied());
    let profile_mean = mean(&mut profile.iter().copied());

    let (mut cross, mut chroma_sq, mut profile_sq) = (0., 0., 0.);
    for (class, &value) in chroma.iter().enumerate() {
        let x = value - chroma_mean;
        let y = profile[(class + PITCH_CLASSES - tonic) % PITCH_CLASSES] - profile_mean;
        cross += x * y;
        chroma_sq += x * x;
        profile_sq += y * y;
    }
    let scale = (chroma_sq * profile_sq).sqrt();
    if scale <= f32::EPSILON {
        return 0.;
    }
    cross / scale
}

/// The key of `mono`, `None` when no key fits well (drums, noise, atonal).
pub fn detect(mono: &[f32], rate: u32) -> Option<Key> {
    of(&chroma(mono, rate as f32))
}

/// The key that sounds with these pitch classes' energies, as [`detect`].
pub(crate) fn of(chroma: &[f32; PITCH_CLASSES]) -> Option<Key> {
    let mut best: Option<(f32, Key)> = None;
    for (mode, profile) in [(Mode::Major, &MAJOR_PROFILE), (Mode::Minor, &MINOR_PROFILE)] {
        for tonic in 0..PITCH_CLASSES {
            let score = fit(chroma, profile, tonic);
            if best.is_none_or(|(top, _)| score > top) {
                best = Some((
                    score,
                    Key {
                        tonic: tonic as u8,
                        mode,
                    },
                ));
            }
        }
    }
    best.filter(|(score, _)| *score >= MIN_FIT)
        .map(|(_, key)| key)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    const A4_NOTE: f32 = 69.;
    const A4_HZ: f32 = 440.;

    fn note_hz(note: u8) -> f32 {
        A4_HZ * 2f32.powf((note as f32 - A4_NOTE) / PITCH_CLASSES as f32)
    }

    const RATE: u32 = 11_025;
    const C: u8 = 0;
    const A: u8 = 9;

    /// Two seconds per chord, each chord's MIDI notes as sines.
    fn chords(progression: &[&[u8]], rounds: usize) -> Vec<f32> {
        let per_chord = 2 * RATE as usize;
        let mut out = Vec::new();
        for _ in 0..rounds {
            for chord in progression {
                out.extend((0..per_chord).map(|n| {
                    let t = n as f32 / RATE as f32;
                    chord
                        .iter()
                        .map(|&note| (2. * PI * note_hz(note) * t).sin())
                        .sum::<f32>()
                        * 0.2
                }));
            }
        }
        out
    }

    #[test]
    fn a_major_cadence_is_its_key() {
        // C - F - G - C, with the bass an octave down.
        let cadence: [&[u8]; 4] = [
            &[48, 60, 64, 67],
            &[53, 65, 69, 72],
            &[55, 67, 71, 74],
            &[48, 60, 64, 67],
        ];
        let key = detect(&chords(&cadence, 4), RATE).expect("a key");
        assert_eq!(
            key,
            Key {
                tonic: C,
                mode: Mode::Major
            }
        );
    }

    #[test]
    fn a_minor_cadence_is_its_key() {
        // Am - Dm - E - Am.
        let cadence: [&[u8]; 4] = [
            &[45, 57, 60, 64],
            &[50, 62, 65, 69],
            &[52, 64, 68, 71],
            &[45, 57, 60, 64],
        ];
        let key = detect(&chords(&cadence, 4), RATE).expect("a key");
        assert_eq!(
            key,
            Key {
                tonic: A,
                mode: Mode::Minor
            }
        );
    }

    const C_CHORD: &[u8] = &[48, 60, 64, 67];
    const G_CHORD: &[u8] = &[55, 67, 71, 74];
    const A_MINOR_CHORD: &[u8] = &[45, 57, 60, 64];
    /// E major with the bass on E: the dominant of A minor.
    const E_CHORD: &[u8] = &[52, 64, 68, 71];

    #[test]
    fn a_long_dominant_is_not_the_tonic() {
        // C - G - G - C: half the time is spent on G.
        let cadence = [C_CHORD, G_CHORD, G_CHORD, C_CHORD];
        let key = detect(&chords(&cadence, 4), RATE).expect("a key");
        assert_eq!(
            key,
            Key {
                tonic: C,
                mode: Mode::Major
            }
        );
    }

    #[test]
    fn a_long_major_dominant_in_minor_is_not_the_tonic() {
        // Am - E - E - Am.
        let cadence = [A_MINOR_CHORD, E_CHORD, E_CHORD, A_MINOR_CHORD];
        let key = detect(&chords(&cadence, 4), RATE).expect("a key");
        assert_eq!(
            key,
            Key {
                tonic: A,
                mode: Mode::Minor
            }
        );
    }

    #[test]
    fn silence_has_no_key() {
        assert_eq!(detect(&vec![0.; 10 * RATE as usize], RATE), None);
    }

    /// Every pair of the 24 keys: a song moves only where that makes it mix, up if it can.
    #[test]
    fn a_key_moves_by_a_semitone_only_where_that_makes_it_mix() {
        let keys: Vec<Key> = [Mode::Major, Mode::Minor]
            .into_iter()
            .flat_map(|mode| (0..12).map(move |tonic| Key { tonic, mode }))
            .collect();
        let (mut kept, mut up, mut down, mut left) = (0, 0, 0, 0);

        for &playing in &keys {
            for &next in &keys {
                let moved = |by| next.raised(by).mixes_with(playing);
                match next.shift_onto(playing) {
                    None if next.mixes_with(playing) => kept += 1,
                    None => {
                        assert!(!moved(1) && !moved(-1), "{next:?} onto {playing:?}");
                        left += 1;
                    }
                    Some(1) if !next.mixes_with(playing) && moved(1) => up += 1,
                    Some(-1) if !next.mixes_with(playing) && !moved(1) && moved(-1) => down += 1,
                    by => panic!("{next:?} onto {playing:?}: {by:?}"),
                }
            }
        }

        // Of 24 partners 4 mix as they are and 7 more with a semitone.
        assert_eq!((kept, up, down, left), (96, 96, 72, 312));
    }

    #[test]
    fn the_wheel_mixes_neighbours_only() {
        let c_major = Key {
            tonic: C,
            mode: Mode::Major,
        };
        let a_minor = Key {
            tonic: A,
            mode: Mode::Minor,
        };
        let g_major = Key {
            tonic: 7,
            mode: Mode::Major,
        };
        let f_major = Key {
            tonic: 5,
            mode: Mode::Major,
        };
        let d_major = Key {
            tonic: 2,
            mode: Mode::Major,
        };
        let e_minor = Key {
            tonic: 4,
            mode: Mode::Minor,
        };

        assert_eq!(c_major.camelot(), 8);
        assert_eq!(a_minor.camelot(), 8);
        assert!(c_major.mixes_with(a_minor), "relative minor");
        assert!(
            c_major.mixes_with(g_major) && c_major.mixes_with(f_major),
            "a fifth"
        );
        assert!(!c_major.mixes_with(d_major), "two fifths");
        assert!(!c_major.mixes_with(e_minor), "minor of a neighbour");
        // E major is 12B and B major 1B: the wheel wraps around.
        let e_major = Key {
            tonic: 4,
            mode: Mode::Major,
        };
        let b_major = Key {
            tonic: 11,
            mode: Mode::Major,
        };
        assert_eq!((e_major.camelot(), b_major.camelot()), (12, 1));
        assert!(e_major.mixes_with(b_major));
    }
}
