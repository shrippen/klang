//! An order in which each song leads well into the next: close in sound, tempo and key.
//!
//! ```text
//! playlist:  A  B  C  D  x            x: not analysed
//! smoothed:  A ─► C ─► D ─► B,  x     A stays first, x goes to the end
//!            nearest next song, then stretches turned around while that shortens the way
//! ```

use std::collections::HashSet;

use klang_audiomuse::Score;
use klang_navidrome::Song;
use klang_smartmix::{Key, Mode};

use super::{Sound, Tempo, distance, valence};
use crate::library::Error;

/// What two keys that do not mix add to the gap of two songs, in units of valence.
const KEY_WEIGHT: f32 = 0.3;
/// What a song right behind itself adds: more than any way around it.
const REPEAT_GAP: f32 = 100.0;
/// Songs of a list asked about and ordered at most: each costs a request, and the gaps grow
/// with the square of the count (2000 songs: 16 MB).
const MOST: usize = 2000;
/// Scores failing in a row mean that the server does not answer, not that a song is odd.
const GIVE_UP: usize = 3;
/// Rounds of improving: a bound for long lists, short ones settle before it.
const ROUNDS: usize = 12;
/// A change must shorten the way by this much, so that rounding cannot go in circles.
const GAIN: f32 = 1e-4;
/// Pitch classes of the notes A to G, C being 0.
const NOTES: [u8; 7] = [9, 11, 0, 2, 4, 5, 7];
const SEMITONES: u8 = 12;

/// The scores of the first `MOST` songs, each asked once by `ask`. A song whose score fails
/// counts as not analysed; `GIVE_UP` failures in a row, or no score besides them, are the
/// error. None without any score, or once `wanted` says no.
pub(crate) fn gather(
    songs: &[Song],
    wanted: &dyn Fn() -> bool,
    mut ask: impl FnMut(&str) -> Result<Vec<Score>, Error>,
) -> Result<Option<Vec<Score>>, Error> {
    let mut asked = HashSet::new();
    let mut scores = Vec::new();
    let mut failed = None;
    let mut in_a_row = 0;

    let ids = songs.iter().take(MOST).map(|song| song.id.as_str());
    for id in ids.filter(|id| asked.insert(*id)) {
        if !wanted() {
            return Ok(None);
        }
        match ask(id) {
            Ok(found) => {
                scores.extend(found);
                in_a_row = 0;
            }
            Err(why) if in_a_row + 1 == GIVE_UP => return Err(why),
            Err(why) => {
                failed = Some(why);
                in_a_row += 1;
            }
        }
    }

    match failed {
        Some(why) if scores.is_empty() => Err(why),
        _ => Ok((!scores.is_empty()).then_some(scores)),
    }
}

/// The songs from the first analysed one on, each leading into the next; those without a
/// score keep their order behind them, as do those after the first `MOST`.
pub(crate) fn order(mut songs: Vec<Song>, scores: &[Score]) -> Vec<Song> {
    let beyond = songs.split_off(songs.len().min(MOST));
    let score_of = |song: &Song| scores.iter().find(|score| score.id == song.id);
    let (known, rest): (Vec<Song>, Vec<Song>) =
        songs.into_iter().partition(|song| score_of(song).is_some());

    let heard: Vec<&Score> = known.iter().filter_map(score_of).collect();
    let keys: Vec<Option<Key>> = heard.iter().map(|score| key(score)).collect();
    let gaps = Gaps::new(&sounds(&known, &heard), &keys);
    let mut path = gaps.nearest_first();
    gaps.improve(&mut path);

    let mut ordered: Vec<Song> = path.iter().map(|&at| known[at].clone()).collect();
    ordered.extend(rest);
    ordered.extend(beyond);
    ordered
}

/// The songs as points in the space of sound, each beside its score.
fn sounds(songs: &[Song], heard: &[&Score]) -> Vec<Sound> {
    let energy = ranks(heard.iter().map(|score| score.energy.unwrap_or(0.0)));
    let mood = ranks(heard.iter().map(|score| valence(score)));
    let placed = songs.iter().zip(heard).zip(energy.into_iter().zip(mood));
    placed
        .map(|((song, score), (energy, valence))| Sound {
            song: song.clone(),
            energy,
            valence,
            bpm: score
                .tempo
                .or(song.bpm.map(|bpm| bpm as f32))
                .unwrap_or(0.0),
        })
        .collect()
}

/// Each value's rank from 0 to 1. Unlike the catalog's ranks, equal values share one: two
/// songs that sound the same are no distance apart.
fn ranks(values: impl Iterator<Item = f32>) -> Vec<f32> {
    let values: Vec<f32> = values.collect();
    let mut sorted = values.clone();
    sorted.sort_by(f32::total_cmp);

    let last = sorted.len().saturating_sub(1).max(1) as f32;
    let rank = |value: &f32| sorted.partition_point(|other| other.total_cmp(value).is_lt());
    values
        .iter()
        .map(|value| rank(value) as f32 / last)
        .collect()
}

/// The key AudioMuse-AI names, e.g. "D#" and "minor".
fn key(score: &Score) -> Option<Key> {
    let mut letters = score.key.as_deref()?.chars();
    let note = letters.next()?.to_ascii_uppercase();
    let natural = *NOTES.get((note as usize).checked_sub('A' as usize)?)?;
    let tonic = match letters.next() {
        Some('#') => natural + 1,
        Some('b') => natural + SEMITONES - 1,
        _ => natural,
    } % SEMITONES;
    let mode = match score.scale.as_deref()? {
        "major" => Mode::Major,
        "minor" => Mode::Minor,
        _ => return None,
    };
    Some(Key { tonic, mode })
}

/// How far apart every two songs are.
struct Gaps {
    count: usize,
    gaps: Vec<f32>,
}

impl Gaps {
    fn new(sounds: &[Sound], keys: &[Option<Key>]) -> Gaps {
        let count = sounds.len();
        let mut gaps = vec![0.0; count * count];
        for (a, from) in sounds.iter().enumerate() {
            for (b, to) in sounds.iter().enumerate().skip(a + 1) {
                let near = Tempo::Near(from.bpm);
                let clash = matches!((keys[a], keys[b]), (Some(x), Some(y)) if !x.mixes_with(y));
                let gap = if from.song.id == to.song.id {
                    REPEAT_GAP
                } else {
                    distance(to, from.valence, from.energy, near)
                        + if clash { KEY_WEIGHT } else { 0.0 }
                };
                gaps[a * count + b] = gap;
                gaps[b * count + a] = gap;
            }
        }
        Gaps { count, gaps }
    }

    fn between(&self, a: usize, b: usize) -> f32 {
        self.gaps[a * self.count + b]
    }

    /// From the first song always to the nearest one left; of equals the earlier one.
    fn nearest_first(&self) -> Vec<usize> {
        let mut left: Vec<usize> = (1..self.count).collect();
        let mut path: Vec<usize> = (0..self.count.min(1)).collect();
        while let Some(&last) = path.last() {
            let nearest = left.iter().enumerate().min_by(|a, b| {
                self.between(last, *a.1)
                    .total_cmp(&self.between(last, *b.1))
            });
            let Some((place, _)) = nearest else {
                break;
            };
            path.push(left.remove(place));
        }
        path
    }

    /// Turns stretches of the path around while that shortens it (2-opt); the first stays.
    fn improve(&self, path: &mut [usize]) {
        for _ in 0..ROUNDS {
            let mut changed = false;
            for from in 1..path.len() {
                changed |= self.turn_from(path, from);
            }
            if !changed {
                return;
            }
        }
    }

    /// Turns every stretch that begins at `from` and shortens the path.
    fn turn_from(&self, path: &mut [usize], from: usize) -> bool {
        let mut changed = false;
        for to in from + 1..path.len() {
            let before = path[from - 1];
            let (head, tail) = (path[from], path[to]);
            let mut gain = self.between(before, head) - self.between(before, tail);
            if let Some(&after) = path.get(to + 1) {
                gain += self.between(tail, after) - self.between(head, after);
            }
            if gain > GAIN {
                path[from..=to].reverse();
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
