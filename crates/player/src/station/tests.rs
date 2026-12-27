use super::*;

#[test]
fn every_station_has_an_id_that_reads_back() {
    let stations = [
        (Station::Mixed, "mixed"),
        (Station::Loved, "loved"),
        (Station::Fresh, "fresh"),
        (Station::Dusty, "dusty"),
        (Station::Decade(1990), "decade:1990"),
        (Station::Mood(Mood::Calm), "mood:calm"),
        (Station::Mood(Mood::Awake), "mood:awake"),
        (Station::Mood(Mood::Dark), "mood:dark"),
        (Station::Mood(Mood::Bright), "mood:bright"),
    ];
    for (station, id) in stations {
        assert_eq!(station.id(), id);
        assert_eq!(Station::parse(id), Some(station));
    }
    for wrong in ["", "off", "decade:", "decade:x", "decade:1995", "mood:loud"] {
        assert_eq!(Station::parse(wrong), None, "{wrong:?}");
    }
}

/// Eleven songs with ranks 0, 0.1 … 1: 30 % are those up to 0.3 or from 0.7.
#[test]
fn a_mood_takes_the_outer_share_of_its_scale() {
    let sounds: Vec<Sound> = (0..=10)
        .map(|at| Sound {
            song: Song {
                id: at.to_string(),
                ..Song::default()
            },
            energy: at as f32 / 10.0,
            valence: (10 - at) as f32 / 10.0,
            bpm: 0.0,
        })
        .collect();
    let ids = |mood| -> Vec<String> {
        of_mood(sounds.clone(), mood)
            .into_iter()
            .map(|song| song.id)
            .collect()
    };

    assert_eq!(ids(Mood::Calm), ["0", "1", "2", "3"]);
    assert_eq!(ids(Mood::Awake), ["7", "8", "9", "10"]);
    assert_eq!(ids(Mood::Dark), ["7", "8", "9", "10"]);
    assert_eq!(ids(Mood::Bright), ["0", "1", "2", "3"]);
}

#[cfg(feature = "demo")]
mod demo {
    use super::*;
    use crate::date::{clock_today, parse_day};

    fn library(name: &str) -> (Library, std::path::PathBuf) {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
        let dir = std::env::temp_dir().join(format!("klang-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (Library::demo(&world, &dir).unwrap(), dir)
    }

    /// The demo's 1970s and 1990s and 2000s have too few songs to appear.
    #[test]
    fn the_demo_lists_the_stations_with_enough_songs() {
        let (library, dir) = library("stations");
        let listed = library.stations(clock_today()).unwrap();
        let ids: Vec<String> = listed.iter().map(|one| one.station.id()).collect();
        let _ = std::fs::remove_dir_all(dir);

        assert_eq!(
            ids,
            [
                "mixed",
                "loved",
                "fresh",
                "dusty",
                "decade:1980",
                "decade:2010",
                "decade:2020",
                "mood:calm",
                "mood:awake",
                "mood:dark",
                "mood:bright",
            ]
        );
        assert!(
            listed
                .iter()
                .all(|one| one.songs.is_none_or(|songs| songs >= MIN_SONGS))
        );
    }

    #[test]
    fn each_demo_pool_holds_what_its_station_says() {
        let (library, dir) = library("pools");
        let today = clock_today();
        let pool = |id: &str| {
            let station = Station::parse(id).expect("a station");
            let pool = library.station_pool(station, today).unwrap();
            assert!(pool.len() >= MIN_SONGS, "{id}: {}", pool.len());
            pool
        };

        assert!(pool("loved").iter().all(|song| song.starred));
        assert!(
            pool("decade:1980")
                .iter()
                .all(|song| song.year.is_some_and(|year| (1980..1990).contains(&year)))
        );
        assert!(pool("dusty").iter().all(|song| {
            let last = song.played.as_deref().and_then(parse_day);
            last.is_some_and(|last| today - last > 180)
        }));
        pool("mixed");
        pool("fresh");
        pool("mood:calm");
        let _ = std::fs::remove_dir_all(dir);
    }
}
