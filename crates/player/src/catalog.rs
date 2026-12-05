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

fn distance(sound: &Sound, valence: f32, energy: f32) -> f32 {
    (sound.valence - valence).hypot(sound.energy - energy)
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
        .min_by(|a, b| distance(a, valence, energy).total_cmp(&distance(b, valence, energy)))
}

/// The `count` songs nearest to a point, nearest first, leaving out the ids in `skip`.
pub fn nearest_many<'a>(
    sounds: &'a [Sound],
    valence: f32,
    energy: f32,
    count: usize,
    skip: &[String],
) -> Vec<&'a Sound> {
    let mut found: Vec<&Sound> = sounds
        .iter()
        .filter(|sound| !skip.contains(&sound.song.id))
        .collect();
    found.sort_by(|a, b| distance(a, valence, energy).total_cmp(&distance(b, valence, energy)));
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

    #[test]
    fn nearest_many_orders_by_distance() {
        let sounds = [
            sound("far", 0.9, 0.9, 0.0),
            sound("mid", 0.3, 0.3, 0.0),
            sound("near", 0.1, 0.1, 0.0),
        ];
        let ids = |found: Vec<&Sound>| -> Vec<String> {
            found.iter().map(|sound| sound.song.id.clone()).collect()
        };
        assert_eq!(
            ids(nearest_many(&sounds, 0.0, 0.0, 2, &[])),
            ["near", "mid"]
        );
        assert_eq!(
            ids(nearest_many(&sounds, 0.0, 0.0, 2, &["near".into()])),
            ["mid", "far"]
        );
        assert_eq!(nearest_many(&sounds, 0.0, 0.0, 9, &[]).len(), 3);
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
}
