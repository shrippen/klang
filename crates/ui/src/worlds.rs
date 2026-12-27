//! Which world of the ride a song gets. Pure and without chance: the same song in the same
//! place of the queue gets the same world every time.
//!
//! ```text
//!  genres ──► hits per world ─┐
//!  bpm, energy, valence ──────┴─► worlds ranked (ties: by the song's id) ─► first choice,
//!                                 the second where the song before has the first
//! ```

use klang_buehne::ride::world::Kind;

/// What a song says about itself; 0 `bpm` and missing values are unknown.
#[derive(Clone, Debug, Default)]
pub(crate) struct Song {
    pub(crate) id: String,
    pub(crate) genres: Vec<String>,
    pub(crate) bpm: f32,
    pub(crate) energy: Option<f32>,
    pub(crate) valence: Option<f32>,
}

/// What a world suits: parts of genre names, and the mood in its middle.
struct Taste {
    kind: Kind,
    genres: &'static [&'static str],
    bpm: f32,
    energy: f32,
    valence: f32,
}

/// One line per world; a new world is a new line.
const TASTES: [Taste; Kind::ALL.len()] = [
    Taste {
        kind: Kind::City,
        genres: &[
            "electro", "pop", "hip hop", "hip-hop", "rap", "house", "dance", "synth", "disco",
            "funk",
        ],
        bpm: 120.0,
        energy: 0.65,
        valence: 0.7,
    },
    Taste {
        kind: Kind::Mine,
        genres: &["metal", "industrial", "rock", "punk", "hardcore", "grunge"],
        bpm: 140.0,
        energy: 0.85,
        valence: 0.3,
    },
    Taste {
        kind: Kind::Hole,
        genres: &["ambient", "drone", "classic", "klassik", "jazz"],
        bpm: 75.0,
        energy: 0.2,
        valence: 0.4,
    },
];

/// Beats a minute that count as far apart as the whole range of energy.
const BPM_SPAN: f32 = 60.0;
/// A genre that fits counts more than any distance in mood.
const GENRE_WEIGHT: f32 = 10.0;

impl Taste {
    fn score(&self, song: &Song) -> f32 {
        let fits = |genre: &&String| {
            let genre = genre.to_lowercase();
            self.genres.iter().any(|part| genre.contains(part))
        };
        let hits = song.genres.iter().filter(fits).count() as f32;

        let apart = [
            (song.bpm > 0.0).then(|| (song.bpm - self.bpm).abs() / BPM_SPAN),
            song.energy.map(|e| (e - self.energy).abs()),
            song.valence.map(|v| (v - self.valence).abs()),
        ];
        let known: Vec<f32> = apart.into_iter().flatten().collect();
        let distance = known.iter().sum::<f32>() / known.len().max(1) as f32;

        hits * GENRE_WEIGHT - distance
    }
}

/// FNV-1a: the same number for the same id on every run and machine.
fn hash(id: &str, kind: Kind) -> u64 {
    let bytes = id.bytes().chain([kind as u8]);
    bytes.fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// All worlds, the best for the song first.
fn ranked(song: &Song) -> [Kind; Kind::ALL.len()] {
    let mut all: [(f32, u64, Kind); Kind::ALL.len()] = std::array::from_fn(|i| {
        let taste = &TASTES[i];
        (taste.score(song), hash(&song.id, taste.kind), taste.kind)
    });
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    all.map(|(_, _, kind)| kind)
}

/// The world of each song in the order of the queue; never the same twice in a row.
pub(crate) fn assign(songs: &[Song]) -> Vec<Kind> {
    let mut before = None;
    let pick = |song: &Song| {
        let [first, second, ..] = ranked(song);
        let kind = if before == Some(first) { second } else { first };
        before = Some(kind);
        kind
    };
    songs.iter().map(pick).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, genre: &str) -> Song {
        Song {
            id: id.into(),
            genres: vec![genre.into()],
            ..Default::default()
        }
    }

    #[test]
    fn a_genre_names_its_world() {
        let kind = |genre| assign(&[song("a", genre)])[0];
        assert_eq!(kind("Synthpop"), Kind::City);
        assert_eq!(kind("Doom Metal"), Kind::Mine);
        assert_eq!(kind("Ambient"), Kind::Hole);
    }

    #[test]
    fn without_a_genre_tempo_and_energy_decide() {
        let slow = Song {
            bpm: 70.0,
            energy: Some(0.15),
            ..song("a", "Unheard Of")
        };
        let hard = Song {
            bpm: 150.0,
            energy: Some(0.95),
            valence: Some(0.2),
            ..song("a", "")
        };
        assert_eq!(assign(&[slow])[0], Kind::Hole);
        assert_eq!(assign(&[hard])[0], Kind::Mine);
    }

    #[test]
    fn the_same_world_never_comes_twice_in_a_row() {
        let songs = [song("a", "Metal"), song("b", "Metal"), song("c", "Metal")];
        let kinds = assign(&songs);
        assert_eq!(kinds[0], Kind::Mine);
        assert_ne!(kinds[1], Kind::Mine);
        assert_eq!(kinds[2], Kind::Mine);
    }

    #[test]
    fn with_nothing_known_the_id_decides_and_stays() {
        let ids = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let alone = |id| assign(&[song(id, "")])[0];
        let first: Vec<Kind> = ids.iter().map(|id| alone(id)).collect();
        assert_eq!(first, ids.iter().map(|id| alone(id)).collect::<Vec<_>>());
        assert!(Kind::ALL.iter().filter(|k| first.contains(k)).count() > 1);
    }

    /// The ride's page names them for the screen reader, in the kinds' order.
    #[test]
    fn every_world_has_a_name_in_the_ride() {
        let page = include_str!("../qml/modes/LinieRide.qml");
        let names = page
            .split_once("readonly property var worlds: [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .expect("the list of names")
            .0;
        assert_eq!(names.matches("host.t(").count(), Kind::ALL.len());
    }
}
