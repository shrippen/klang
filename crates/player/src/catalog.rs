//! Songs as points in a space of sound: energy, mood (valence) and tempo. The modes place
//! and pick songs by these three numbers.
//!
//! ```text
//!  energy 1 ┤        · loud, dark      · loud, bright
//!           │   ·          ·  ·
//!  energy 0 ┤ · still, dark     · still, bright
//!           └──────────────────────────── valence 0 … 1
//! ```
//! Energy and valence are ranks within the catalog (0 = lowest of these songs, 1 = highest),
//! so the songs fill the space evenly whatever scale the analysis uses.

use klang_audiomuse::Score;
use klang_navidrome::Song;

pub(crate) mod flow;

/// One song and how it sounds.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub song: Song,
    pub energy: f32,
    pub valence: f32,
    /// Beats per minute; 0 when nobody knows.
    pub bpm: f32,
}

/// Moods that raise and lower valence.
const BRIGHT: [&str; 3] = ["happy", "party", "danceable"];
const DARK: [&str; 2] = ["sad", "aggressive"];

/// Sounds from songs and their AudioMuse-AI scores; songs without a score are left out.
pub fn from_scores(songs: Vec<Song>, scores: &[Score]) -> Vec<Sound> {
    let mut sounds: Vec<Sound> = songs
        .into_iter()
        .filter_map(|song| {
            let score = scores.iter().find(|score| score.id == song.id)?;
            let bpm = score
                .tempo
                .or(song.bpm.map(|bpm| bpm as f32))
                .unwrap_or(0.0);
            Some(Sound {
                energy: score.energy.unwrap_or(0.0),
                valence: valence(score),
                bpm,
                song,
            })
        })
        .collect();

    rank(&mut sounds, |sound| &mut sound.energy);
    rank(&mut sounds, |sound| &mut sound.valence);
    sounds
}

fn valence(score: &Score) -> f32 {
    let sum = |names: &[&str]| -> f32 {
        score
            .moods
            .iter()
            .filter(|(name, _)| names.contains(&name.as_str()))
            .map(|(_, value)| value)
            .sum()
    };
    sum(&BRIGHT) - sum(&DARK)
}

/// Replaces each value by its rank from 0 to 1.
fn rank(sounds: &mut [Sound], field: impl Fn(&mut Sound) -> &mut f32) {
    let mut order: Vec<(f32, usize)> = sounds
        .iter_mut()
        .enumerate()
        .map(|(index, sound)| (*field(sound), index))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));

    let last = order.len().saturating_sub(1).max(1) as f32;
    for (place, (_, index)) in order.into_iter().enumerate() {
        *field(&mut sounds[index]) = place as f32 / last;
    }
}

/// Whether tempo counts in nearness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tempo {
    Ignored,
    /// Songs near this many beats per minute are nearer; half and double time match.
    Near(f32),
}

/// An octave of tempo difference weighs like a difference of this much in valence.
const TEMPO_WEIGHT: f32 = 1.0;

/// Octaves apart, half and double time being the same tempo: 0..0.5. 0 if either is unknown.
fn tempo_gap(a: f32, b: f32) -> f32 {
    if a <= 0.0 || b <= 0.0 {
        return 0.0;
    }
    let octaves = (a / b).log2();
    (octaves - octaves.round()).abs()
}

fn distance(sound: &Sound, valence: f32, energy: f32, tempo: Tempo) -> f32 {
    let mood = (sound.valence - valence).hypot(sound.energy - energy);
    match tempo {
        Tempo::Ignored => mood,
        Tempo::Near(bpm) => mood.hypot(TEMPO_WEIGHT * tempo_gap(sound.bpm, bpm)),
    }
}

/// The song nearest to a point, leaving out the ids in `skip`.
pub fn nearest<'a>(
    sounds: &'a [Sound],
    valence: f32,
    energy: f32,
    skip: &[String],
) -> Option<&'a Sound> {
    sounds
        .iter()
        .filter(|sound| !skip.contains(&sound.song.id))
        .min_by(|a, b| {
            let gap = |sound| distance(sound, valence, energy, Tempo::Ignored);
            gap(a).total_cmp(&gap(b))
        })
}

/// The `count` songs nearest to a point, nearest first, each with its distance; leaves out the
/// ids in `skip`.
pub fn nearest_many<'a>(
    sounds: &'a [Sound],
    valence: f32,
    energy: f32,
    tempo: Tempo,
    count: usize,
    skip: &[String],
) -> Vec<(&'a Sound, f32)> {
    let mut found: Vec<(&Sound, f32)> = sounds
        .iter()
        .filter(|sound| !skip.contains(&sound.song.id))
        .map(|sound| (sound, distance(sound, valence, energy, tempo)))
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.truncate(count);
    found
}

/// The song whose tempo is nearest to `bpm`, counting half and double time as a match.
pub fn by_tempo<'a>(sounds: &'a [Sound], bpm: f32, skip: &[String]) -> Option<&'a Sound> {
    let gap = |sound: &Sound| -> f32 {
        [0.5, 1.0, 2.0]
            .iter()
            .map(|factor| (sound.bpm * factor - bpm).abs())
            .fold(f32::MAX, f32::min)
    };
    sounds
        .iter()
        .filter(|sound| sound.bpm > 0.0 && !skip.contains(&sound.song.id))
        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
}

/// Stepping stones on the straight line from one song to another: `steps` songs between,
/// each the nearest unused one to its point on the line.
pub fn bridge(sounds: &[Sound], from: &Sound, to: &Sound, steps: usize) -> Vec<Sound> {
    let mut used = vec![from.song.id.clone(), to.song.id.clone()];
    let mut path = vec![from.clone()];

    for step in 1..=steps {
        let share = step as f32 / (steps + 1) as f32;
        let valence = from.valence + (to.valence - from.valence) * share;
        let energy = from.energy + (to.energy - from.energy) * share;
        let Some(stone) = nearest(sounds, valence, energy, &used) else {
            break;
        };
        used.push(stone.song.id.clone());
        path.push(stone.clone());
    }
    path.push(to.clone());
    path
}

/// A song shorter than this (or of unknown length) is no candidate for [`fill`].
const FILL_SONG_MIN_S: u32 = 60;
/// A rest shorter than this ends the plan.
const FILL_TAIL_MIN_S: f32 = 45.0;
/// Where in a song the arc is read: about half an average song after its start.
const FILL_MID_S: f32 = 180.0;
const MOOD_MID: f32 = 0.5;
/// How much a valence away from the middle counts against a song, next to its energy.
const MOOD_WEIGHT: f32 = 0.25;

/// One song in a [`fill`] plan: it begins `at` seconds in and is heard for `len` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot<'a> {
    pub sound: &'a Sound,
    pub at: f32,
    pub len: f32,
    /// The song is longer than the time left: it is cut at the end.
    pub cut: bool,
}

/// Songs laid along an energy arc so that their lengths add up to `total_s`.
///
/// `arc` is the wanted energy (0..1) at evenly spaced points over the whole span, read by
/// linear interpolation. Each song is used once, nearest to the arc first (a mood near the
/// middle breaks ties). A song that fits the time left is preferred; only if none does, the
/// last one is cut. What is left when less than `FILL_TAIL_MIN_S` remains stays silent.
pub fn fill<'a>(sounds: &'a [Sound], total_s: f32, arc: &[f32]) -> Vec<Slot<'a>> {
    let mut plan: Vec<Slot> = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    let mut at = 0.0;

    while total_s - at > FILL_TAIL_MIN_S {
        let want = arc_at(arc, ((at + FILL_MID_S) / total_s).min(1.0));
        let left = total_s - at;
        let pick =
            closest(sounds, want, &used, left).or_else(|| closest(sounds, want, &used, f32::MAX));
        let Some(sound) = pick else {
            break;
        };

        let length = sound.song.duration_s as f32;
        let len = length.min(left);
        used.push(&sound.song.id);
        plan.push(Slot {
            sound,
            at,
            len,
            cut: len < length,
        });
        at += len;
    }
    plan
}

/// The arc's value at `share` (0..1) of its way; a flat middle without points.
fn arc_at(arc: &[f32], share: f32) -> f32 {
    let Some(last) = arc.len().checked_sub(1) else {
        return MOOD_MID;
    };
    let place = share.clamp(0.0, 1.0) * last as f32;
    let low = place.floor() as usize;
    let high = (low + 1).min(last);
    arc[low] + (arc[high] - arc[low]) * (place - low as f32)
}

/// The unused candidate nearest to the wanted energy that is not longer than `max_s`.
fn closest<'a>(sounds: &'a [Sound], want: f32, used: &[&str], max_s: f32) -> Option<&'a Sound> {
    let gap = |sound: &Sound| {
        (sound.energy - want).abs() + MOOD_WEIGHT * (sound.valence - MOOD_MID).abs()
    };
    sounds
        .iter()
        .filter(|sound| sound.song.duration_s >= FILL_SONG_MIN_S)
        .filter(|sound| sound.song.duration_s as f32 <= max_s)
        .filter(|sound| !used.contains(&sound.song.id.as_str()))
        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(id: &str, valence: f32, energy: f32, bpm: f32) -> Sound {
        let song = Song {
            id: id.into(),
            ..Default::default()
        };
        Sound {
            song,
            energy,
            valence,
            bpm,
        }
    }

    #[test]
    fn scores_become_ranks() {
        let songs: Vec<Song> = ["a", "b", "c"]
            .iter()
            .map(|id| Song {
                id: (*id).into(),
                ..Default::default()
            })
            .collect();
        let score = |id: &str, energy: f32, happy: f32| Score {
            id: id.into(),
            tempo: Some(120.0),
            energy: Some(energy),
            key: None,
            scale: None,
            moods: vec![("happy".into(), happy), ("sad".into(), 0.5)],
            genres: vec![],
        };
        let sounds = from_scores(
            songs,
            &[
                score("a", 0.02, 0.9),
                score("b", 0.3, 0.1),
                score("c", 0.1, 0.5),
            ],
        );
        let find = |id: &str| sounds.iter().find(|sound| sound.song.id == id).unwrap();
        assert_eq!(
            (find("a").energy, find("b").energy, find("c").energy),
            (0.0, 1.0, 0.5)
        );
        assert_eq!((find("a").valence, find("b").valence), (1.0, 0.0));
    }

    #[test]
    fn nearest_skips_what_is_asked() {
        let sounds = [sound("a", 0.1, 0.1, 0.0), sound("b", 0.9, 0.9, 0.0)];
        assert_eq!(nearest(&sounds, 0.0, 0.0, &[]).unwrap().song.id, "a");
        assert_eq!(
            nearest(&sounds, 0.0, 0.0, &["a".into()]).unwrap().song.id,
            "b"
        );
    }

    fn ids(found: Vec<(&Sound, f32)>) -> Vec<String> {
        found
            .iter()
            .map(|(sound, _)| sound.song.id.clone())
            .collect()
    }

    #[test]
    fn nearest_many_orders_by_distance() {
        let sounds = [
            sound("far", 0.9, 0.9, 0.0),
            sound("mid", 0.3, 0.3, 0.0),
            sound("near", 0.1, 0.1, 0.0),
        ];
        let many =
            |count, skip: &[String]| nearest_many(&sounds, 0.0, 0.0, Tempo::Ignored, count, skip);
        assert_eq!(ids(many(2, &[])), ["near", "mid"]);
        assert_eq!(ids(many(2, &["near".into()])), ["mid", "far"]);
        assert_eq!(many(9, &[]).len(), 3);
        assert!((many(1, &[])[0].1 - 0.1_f32.hypot(0.1)).abs() < 1e-6);
    }

    #[test]
    fn tempo_breaks_ties_in_sound() {
        let sounds = [
            sound("slow", 0.5, 0.5, 80.0),
            sound("fast", 0.5, 0.5, 125.0),
        ];
        let found = nearest_many(&sounds, 0.5, 0.5, Tempo::Near(120.0), 2, &[]);
        assert_eq!(ids(found), ["fast", "slow"]);
    }

    #[test]
    fn tempo_counts_half_and_double_time() {
        let sounds = [
            sound("close", 0.5, 0.5, 100.0),
            sound("half", 0.5, 0.5, 61.0),
        ];
        let found = nearest_many(&sounds, 0.5, 0.5, Tempo::Near(120.0), 2, &[]);
        assert_eq!(ids(found), ["half", "close"]);
    }

    #[test]
    fn tempo_weighs_against_sound() {
        let sounds = [
            sound("same_tempo", 0.9, 0.5, 120.0),
            sound("same_mood", 0.5, 0.5, 120.0 * 2f32.sqrt()),
        ];
        let at = |tempo| nearest_many(&sounds, 0.5, 0.5, tempo, 2, &[]);
        assert_eq!(ids(at(Tempo::Ignored)), ["same_mood", "same_tempo"]);
        // Half an octave off weighs 0.5; a valence gap of 0.4 is less.
        assert_eq!(ids(at(Tempo::Near(120.0))), ["same_tempo", "same_mood"]);
    }

    #[test]
    fn unknown_tempo_costs_nothing() {
        let sounds = [
            sound("unknown", 0.5, 0.5, 0.0),
            sound("known", 0.5, 0.5, 90.0),
        ];
        let found = nearest_many(&sounds, 0.5, 0.5, Tempo::Near(120.0), 2, &[]);
        assert_eq!(found[0].0.song.id, "unknown");
        assert_eq!(found[0].1, 0.0);
        // A point without a known tempo is a point without a tempo wish.
        let found = nearest_many(&sounds, 0.5, 0.5, Tempo::Near(0.0), 2, &[]);
        assert_eq!(found[1].1, 0.0);
    }

    #[test]
    fn tempo_matches_half_and_double_time() {
        let sounds = [sound("slow", 0.5, 0.5, 64.0), sound("mid", 0.5, 0.5, 100.0)];
        assert_eq!(by_tempo(&sounds, 128.0, &[]).unwrap().song.id, "slow");
    }

    #[test]
    fn a_bridge_walks_the_line() {
        let sounds: Vec<Sound> = (0..=10)
            .map(|i| sound(&i.to_string(), i as f32 / 10.0, i as f32 / 10.0, 0.0))
            .collect();
        let path = bridge(&sounds, &sounds[0], &sounds[10], 4);
        let ids: Vec<&str> = path.iter().map(|sound| sound.song.id.as_str()).collect();
        assert_eq!(ids, ["0", "2", "4", "6", "8", "10"]);
    }

    fn timed(id: &str, energy: f32, secs: u32) -> Sound {
        let mut made = sound(id, 0.5, energy, 0.0);
        made.song.duration_s = secs;
        made
    }

    fn slot_ids<'a>(plan: &[Slot<'a>]) -> Vec<&'a str> {
        plan.iter()
            .map(|slot| slot.sound.song.id.as_str())
            .collect()
    }

    #[test]
    fn a_fill_adds_up_to_the_time() {
        let sounds: Vec<Sound> = (0..20)
            .map(|i| timed(&i.to_string(), i as f32 / 20.0, 150 + i * 10))
            .collect();
        let plan = fill(&sounds, 1200.0, &[0.5]);
        let end = plan.last().map(|slot| slot.at + slot.len).unwrap();

        assert!(end <= 1200.0 && end > 1200.0 - FILL_TAIL_MIN_S);
        assert!(plan.iter().all(|slot| !slot.cut));
        assert!(
            plan.windows(2)
                .all(|pair| pair[1].at == pair[0].at + pair[0].len)
        );
    }

    #[test]
    fn a_fill_follows_the_arc_and_uses_songs_once() {
        let sounds: Vec<Sound> = (0..20)
            .map(|i| timed(&i.to_string(), i as f32 / 19.0, 100))
            .collect();
        let plan = fill(&sounds, 500.0, &[0.0, 1.0]);
        let energies: Vec<f32> = plan.iter().map(|slot| slot.sound.energy).collect();

        assert!(energies.windows(2).all(|pair| pair[0] < pair[1]));
        let mut seen = slot_ids(&plan);
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), plan.len());
    }

    #[test]
    fn a_fill_cuts_the_last_song_only_when_none_fits() {
        let sounds = [timed("a", 0.5, 300), timed("b", 0.5, 300)];
        let plan = fill(&sounds, 400.0, &[0.5]);

        assert_eq!(slot_ids(&plan), ["a", "b"]);
        assert_eq!((plan[1].len, plan[1].cut), (100.0, true));
        assert!(!plan[0].cut);
    }

    #[test]
    fn a_fill_prefers_a_song_that_fits() {
        let sounds = [timed("near-long", 0.5, 500), timed("far-short", 0.9, 100)];
        let plan = fill(&sounds, 140.0, &[0.5]);

        assert_eq!(slot_ids(&plan), ["far-short"]);
        assert!(!plan[0].cut);
    }

    #[test]
    fn a_fill_skips_songs_without_a_length() {
        let sounds = [timed("none", 0.5, 0), timed("short", 0.5, 30)];
        assert!(fill(&sounds, 600.0, &[0.5]).is_empty());
    }

    #[test]
    fn a_fill_with_too_few_songs_ends_early() {
        let sounds = [timed("a", 0.5, 200)];
        let plan = fill(&sounds, 1000.0, &[0.5]);

        assert_eq!(slot_ids(&plan), ["a"]);
        assert!(fill(&[], 1000.0, &[0.5]).is_empty());
    }

    #[test]
    fn a_fill_leaves_a_short_rest_silent() {
        let sounds = [timed("a", 0.5, 200), timed("b", 0.5, 100)];
        let plan = fill(&sounds, 230.0, &[0.5]);
        assert_eq!(slot_ids(&plan), ["a"]);
    }
}
