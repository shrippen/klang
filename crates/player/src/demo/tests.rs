use std::path::Path;

use klang_dsp::loudness::Meter;
use klang_dsp::settings::{Band, FilterKind};
use klang_dsp::{Chain, DspSettings, End, Hearing, Layout};
use klang_smartmix::{Clip, EXCERPT_SECONDS};

use super::*;

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
/// 2026-11-29 as days since 1970-01-01.
const TODAY: i64 = 20_786;
const TEMPO_TOLERANCE: f32 = 4.0;

fn demo() -> Demo {
    Demo::load_on(Path::new(WORLD), TODAY).expect("demo world")
}

fn song(demo: &Demo, title: &str) -> Song {
    let found = demo.search(title, usize::MAX).songs;
    found
        .into_iter()
        .find(|song| song.title == title)
        .unwrap_or_else(|| panic!("no song {title}"))
}

#[test]
fn the_world_loads() {
    let demo = demo();
    assert!((16..=20).contains(&demo.albums.len()));
    assert!(demo.tracks.iter().all(|track| track.song.suffix == "wav"));
    assert!(demo.tracks.iter().all(|track| track.song.gain.is_none()));

    let (album, songs) = demo.album("harbour-lights").expect("Theo's score");
    assert_eq!(album.artist, "Theo Lindqvist");
    assert_eq!(songs.len(), 4);
    assert_eq!(songs[1].title, "Nebelhorn");
    assert_eq!(songs[1].duration_s, 236);
    assert_eq!(album.played.as_deref(), Some("2026-11-29T12:00:00Z"));
}

/// "Looking back" shows the hours the world names, this year's and the last's, on their days.
#[test]
fn the_past_song_by_song_adds_up_to_the_worlds_hours() {
    let demo = demo();
    let log = demo.listens(TODAY);
    assert_eq!(log, demo.listens(TODAY));

    let newest = demo.history().iter().map(|share| share.year).max().unwrap();
    let this_year = log.last().unwrap().year;
    let new_year = crate::date::days_from_civil(this_year.into(), 1, 1);
    let passed = (TODAY - new_year) as f64 / 365.0;
    for share in demo.history() {
        let year = this_year - (newest - share.year);
        let of = |l: &&Listen| l.year == year && l.album_id == share.album_id;
        let heard: f64 = log.iter().filter(of).map(|l| l.seconds / 3600.0).sum();
        let named = match newest - share.year {
            0 => share.hours * passed,
            1 => share.hours,
            _ => 0.0,
        };
        // At most one song more.
        assert!((named..named + 0.5).contains(&heard), "{share:?}: {heard}");
    }

    let days: Vec<i64> = log.iter().map(|l| l.at.unwrap() / 86_400).collect();
    assert!(days.is_sorted() && *days.last().unwrap() < TODAY);
    assert!(
        days.contains(&(TODAY - 1)) || days.contains(&(TODAY - 2)),
        "nothing lately"
    );
}

/// Early in January the year's hours are not all heard yet.
#[test]
fn a_young_year_has_no_impossible_days() {
    let second_of_january = crate::date::days_from_civil(2027, 1, 2);
    let log = demo().listens(second_of_january);
    let heard: f64 = log
        .iter()
        .filter(|l| l.year == 2027)
        .map(|l| l.seconds / 3600.0)
        .sum();
    assert!(heard < 6.0, "{heard} hours on one day");
}

#[test]
fn the_demo_has_playlists_made_of_its_songs() {
    let demo = demo();
    let lists = demo.playlists();

    assert_eq!(lists.len(), 3);
    assert!(lists.iter().any(|list| list.readonly));
    for list in &lists {
        let (again, songs) = demo.playlist(&list.id).expect("its own id");
        assert_eq!(&again, list);
        assert!(!songs.is_empty());
        assert_eq!(songs.len() as u32, list.song_count);
        assert!(list.cover.is_some());
    }
    assert!(demo.playlist("nope").is_none());
}

#[test]
fn songs_put_into_a_playlist_show_in_it() {
    let demo = demo();
    let (before, songs) = demo.playlist("late-night").unwrap();
    let extra: Vec<String> = demo
        .random(20)
        .into_iter()
        .map(|song| song.id)
        .filter(|id| songs.iter().all(|song| &song.id != id))
        .take(2)
        .collect();

    demo.add_to_playlist("late-night", &extra).unwrap();
    let (after, songs) = demo.playlist("late-night").unwrap();

    assert_eq!(after.song_count, before.song_count + 2);
    let tail: Vec<&str> = songs[songs.len() - 2..]
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(tail, extra);
    assert!(demo.add_to_playlist("most-played", &extra).is_none());
    assert!(demo.add_to_playlist("nope", &extra).is_none());
}

#[test]
fn a_new_playlist_is_listed_with_its_songs() {
    let demo = demo();
    let ids: Vec<String> = demo.random(3).into_iter().map(|song| song.id).collect();

    let made = demo.create_playlist("Mine", &ids).unwrap();

    assert_eq!((made.name.as_str(), made.song_count), ("Mine", 3));
    assert!(!made.readonly);
    assert_eq!(demo.playlists().len(), 4);
    let (_, songs) = demo.playlist(&made.id).unwrap();
    let got: Vec<String> = songs.into_iter().map(|song| song.id).collect();
    assert_eq!(got, ids);
}

fn ids_of(demo: &Demo, id: &str) -> Vec<String> {
    let (_, songs) = demo.playlist(id).unwrap();
    songs.into_iter().map(|song| song.id).collect()
}

#[test]
fn a_playlist_is_renamed_and_deleted() {
    let demo = demo();

    demo.rename_playlist("late-night", "Dusk").unwrap();
    assert_eq!(demo.playlist("late-night").unwrap().0.name, "Dusk");
    assert!(demo.rename_playlist("most-played", "x").is_none());
    assert!(demo.rename_playlist("nope", "x").is_none());

    demo.delete_playlist("late-night").unwrap();
    assert!(demo.playlist("late-night").is_none());
    assert_eq!(demo.playlists().len(), 2);
    assert!(demo.delete_playlist("most-played").is_none());
    assert!(demo.delete_playlist("late-night").is_none());
}

#[test]
fn songs_are_removed_by_place_and_rewritten_in_order() {
    let demo = demo();
    let before = ids_of(&demo, "late-night");

    demo.remove_from_playlist("late-night", 1).unwrap();
    let mut left = before.clone();
    left.remove(1);
    assert_eq!(ids_of(&demo, "late-night"), left);
    assert!(demo.remove_from_playlist("late-night", 99).is_none());
    assert!(demo.remove_from_playlist("most-played", 0).is_none());

    left.reverse();
    demo.set_playlist_songs("late-night", &left).unwrap();
    assert_eq!(ids_of(&demo, "late-night"), left);
    assert_eq!(
        demo.playlist("late-night").unwrap().0.song_count as usize,
        left.len()
    );
}

#[test]
fn search_ignores_case() {
    let demo = demo();
    let found = demo.search("NEBELHORN", 50).songs;
    assert!(found.len() >= 2, "{found:?}");
    assert!(found.iter().all(|song| {
        let text = format!("{} {} {}", song.title, song.artist, song.album).to_lowercase();
        text.contains("nebelhorn")
    }));
    assert_eq!(demo.search("nebelhorn", 1).songs.len(), 1);
}

#[test]
fn search_finds_albums_and_artists_too() {
    let demo = demo();
    let found = demo.search("lindqvist", 50);
    assert!(
        found
            .albums
            .iter()
            .any(|album| album.id == "harbour-lights")
    );
    assert_eq!(found.artists.len(), 1, "{:?}", found.artists);

    let (artist, albums) = demo.artist(&found.artists[0].id).expect("the artist found");
    assert_eq!(artist.name, "Theo Lindqvist");
    assert_eq!(artist.album_count as usize, albums.len());
    assert!(albums.iter().all(|album| album.artist == artist.name));
}

#[test]
fn an_artist_has_a_bio_similar_artists_and_top_songs() {
    let demo = demo();
    let id = "Theo Lindqvist";
    let info = demo.artist_info(id).expect("a known artist");

    assert!(info.biography.contains(id));
    assert!(!info.similar.is_empty());
    assert!(info.similar.iter().all(|other| other.id != id));
    assert!(demo.artist_info("nobody").is_none());

    let top = demo.top_songs(id, 3);
    assert!(!top.is_empty() && top.len() <= 3);
    assert!(top.iter().all(|song| song.artist == id));
}

#[test]
fn albums_by_artist_rating_year_and_genre() {
    let demo = demo();
    let all = |order| demo.albums(order, usize::MAX, 0);

    let artists: Vec<String> = all(AlbumOrder::AlphabeticalByArtist)
        .iter()
        .map(|a| a.artist.to_lowercase())
        .collect();
    assert!(artists.windows(2).all(|pair| pair[0] <= pair[1]));

    let stars: Vec<u8> = all(AlbumOrder::Highest).iter().map(|a| a.rating).collect();
    assert!(stars.windows(2).all(|pair| pair[0] >= pair[1]));

    let (low, high) = (1990, 2030);
    let up: Vec<Option<u32>> = all(AlbumOrder::Years(low, high))
        .iter()
        .map(|a| a.year)
        .collect();
    let down: Vec<Option<u32>> = all(AlbumOrder::Years(high, low))
        .iter()
        .map(|a| a.year)
        .collect();
    assert!(!up.is_empty());
    assert!(up.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(down, up.iter().rev().cloned().collect::<Vec<_>>());

    let genres = demo.genres();
    assert!(!genres.is_empty());
    let first = &genres[0];
    let of = all(AlbumOrder::Genre(first.name.to_lowercase()));
    assert_eq!(of.len() as u32, first.album_count);
    assert!(
        of.iter()
            .all(|a| a.genre.as_deref() == Some(first.name.as_str()))
    );
    assert!(all(AlbumOrder::Genre("no such genre".into())).is_empty());
}

#[test]
fn albums_come_in_the_asked_order() {
    let demo = demo();
    let all = |order| demo.albums(order, usize::MAX, 0);

    let plays: Vec<u32> = all(AlbumOrder::Frequent)
        .iter()
        .map(|a| a.play_count)
        .collect();
    assert!(plays.windows(2).all(|pair| pair[0] >= pair[1]));

    let years: Vec<Option<u32>> = all(AlbumOrder::Newest).iter().map(|a| a.year).collect();
    assert!(years.windows(2).all(|pair| pair[0] >= pair[1]));

    let played: Vec<Option<String>> = all(AlbumOrder::Recent)
        .iter()
        .map(|a| a.played.clone())
        .collect();
    assert!(played.windows(2).all(|pair| pair[0] >= pair[1]));

    let starred = all(AlbumOrder::Starred);
    assert!(!starred.is_empty() && starred.iter().all(|album| album.starred));

    let names: Vec<String> = all(AlbumOrder::AlphabeticalByName)
        .iter()
        .map(|a| a.name.to_lowercase())
        .collect();
    assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));

    let page = demo.albums(AlbumOrder::Frequent, 3, 2);
    assert_eq!(page, all(AlbumOrder::Frequent)[2..5]);
}

#[test]
fn similar_is_nearest_first_without_itself() {
    let demo = demo();
    let id = song(&demo, "Kran 14").id;
    let near = demo.similar(&id, 5);
    assert_eq!(near.len(), 5);
    assert!(near.iter().all(|neighbour| neighbour.id != id));
    assert!(
        near.windows(2)
            .all(|pair| pair[0].distance <= pair[1].distance)
    );
}

#[test]
fn describe_ranks_by_matching_words() {
    let demo = demo();
    let found = demo.describe("slow piano at night", 5);
    assert_eq!(found.len(), 5);
    assert_eq!(found[0].artist, "Ines Valtonen");

    assert!(demo.describe("zzzz qqqq", 5).is_empty());
    assert_eq!(demo.describe("night", 3).len(), 3);
}

#[test]
fn a_path_ends_on_the_target() {
    let demo = demo();
    let from = song(&demo, "Late Kettle").id;
    let to = song(&demo, "Stahl und Salz").id;
    let path = demo.path(&from, &to, 4);
    assert_eq!(path.len(), 5);
    assert_eq!(path.last().map(|song| song.id.as_str()), Some(to.as_str()));
    assert!(path.iter().all(|song| song.id != from));
}

#[test]
fn scores_carry_the_worlds_numbers() {
    let demo = demo();
    let id = song(&demo, "Kran 14").id;
    let scores = demo.scores(&[id.clone(), "nope".into()]);
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].tempo, Some(132.0));
    assert_eq!(scores[0].key.as_deref(), Some("A"));
    assert_eq!(scores[0].scale.as_deref(), Some("minor"));
    assert_eq!(scores[0].moods.len(), 6);
    assert!(
        scores[0]
            .moods
            .windows(2)
            .all(|pair| pair[0].1 >= pair[1].1)
    );
}

#[test]
fn history_adds_up_to_the_plays() {
    let demo = demo();
    for album in &demo.albums {
        let hours: f64 = demo
            .history()
            .iter()
            .filter(|share| share.album_id == album.id)
            .map(|share| share.hours)
            .sum();
        let plays = hours * 3600.0 / f64::from(album.duration_s);
        assert!(
            (plays - f64::from(album.play_count)).abs() <= 2.0,
            "{}: {plays}",
            album.name
        );
    }
}

/// The smart mix must trust the rendered grids, or the demo cannot show it.
#[test]
fn rendered_songs_are_beat_trackable() {
    let demo = demo();
    let dir = tempfile::tempdir().unwrap();
    let a = song(&demo, "Friday, Elbe");
    let b = song(&demo, "Fähre um Zwei");
    assert!((a.bpm.unwrap() as f32 - b.bpm.unwrap() as f32).abs() < TEMPO_TOLERANCE);

    for (song, end) in [(&a, End::Tail), (&b, End::Head)] {
        let path = dir.path().join(format!("{}.wav", song.id));
        demo.render(song, &path).expect("render");
        assert!(!path.with_extension("wav.part").exists());

        let excerpt = klang_engine::excerpt(&path, end, EXCERPT_SECONDS).expect("excerpt");
        let clip = Clip {
            mono: excerpt.mono,
            rate: excerpt.rate,
            start: excerpt.start,
        };
        let tempo = song.bpm.map(|bpm| bpm as f32);
        let beats = klang_smartmix::analyse(&clip, end, tempo);
        assert!(beats.is_ok(), "{}: {beats:?}", song.title);
    }
}

#[test]
fn covers_are_stable_and_differ_per_album() {
    let demo = demo();
    let dir = tempfile::tempdir().unwrap();
    let make = |id: &str, name: &str| {
        let path = dir.path().join(name);
        demo.cover(id, 64, &path).expect("cover");
        std::fs::read(path).expect("file")
    };
    let one = make("harbour-lights", "one.bmp");
    assert_eq!(one, make("harbour-lights", "again.bmp"));
    assert_eq!(&one[..2], b"BM");

    let mut seen = Vec::new();
    for album in &demo.albums {
        let picture = make(&album.id, "other.bmp");
        assert!(!seen.contains(&picture), "{} looks like another", album.id);
        seen.push(picture);
    }

    assert!(
        demo.cover("nope", 64, &dir.path().join("none.bmp"))
            .is_err()
    );
    assert!(!dir.path().join("none.bmp").exists());
}

#[test]
fn songs_and_albums_carry_the_album_id_as_cover() {
    let demo = demo();
    assert!(
        demo.albums
            .iter()
            .all(|a| a.cover.as_deref() == Some(&a.id))
    );
    assert!(
        demo.tracks
            .iter()
            .all(|t| t.song.cover.as_deref() == Some(&t.song.album_id))
    );
}

/// The demo stands in for a server: what the person marks is there when asked again.
#[test]
fn a_heart_and_stars_are_kept_for_the_run() {
    let demo = demo();
    let (album, songs) = demo
        .albums(AlbumOrder::Newest, usize::MAX, 0)
        .iter()
        .find_map(|album| demo.album(&album.id).filter(|(album, _)| !album.starred))
        .expect("an album without a heart");

    demo.mark(Markable::Album, &album.id, Mark::Starred);
    demo.mark(Markable::Song, &songs[0].id, Mark::Rated(3));
    demo.mark(Markable::Song, &songs[0].id, Mark::Starred);
    demo.mark(Markable::Song, &songs[0].id, Mark::Unstarred);
    demo.mark(Markable::Artist, &album.artist_id, Mark::Rated(4));

    let starred = demo.albums(AlbumOrder::Starred, usize::MAX, 0);
    assert!(starred.iter().any(|one| one.id == album.id));
    let song = demo.song(&songs[0].id).unwrap();
    assert_eq!((song.rating, song.starred), (3, false));
    let (artist, _) = demo.artist(&album.artist_id).unwrap();
    assert_eq!((artist.rating, artist.starred), (4, false));
}

/// The world with the liner notes of one album added, as `demo/world.json` may carry them.
#[test]
fn an_album_of_the_world_may_carry_liner_notes() {
    let text = std::fs::read_to_string(WORLD).expect("world");
    let mut world: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let albums = world["music"]["albums"].as_array_mut().expect("albums");
    let album = albums
        .iter_mut()
        .find(|album| album["id"] == "harbour-lights")
        .expect("the score");
    let liner = serde_json::json!({
        "version": "Extended", "types": ["EP"], "labels": ["Made Up"], "original_year": 1998,
        "release_year": 2016, "disc_titles": ["Score", "Outtakes"], "moods": ["calm"],
        "genres": ["Score", "Ambient"], "compilation": true, "notes": "Made-up words."
    });
    for (key, value) in liner.as_object().expect("object") {
        album[key] = value.clone();
    }
    album["tracks"][3]["disc"] = serde_json::json!(2);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.json");
    std::fs::write(&path, world.to_string()).expect("written");
    let demo = Demo::load_on(&path, TODAY).expect("demo world");

    let (album, songs) = demo.album("harbour-lights").expect("the score");
    let release = album.release;
    assert_eq!(release.version, "Extended");
    assert_eq!(release.types, ["EP"]);
    assert_eq!(release.labels, ["Made Up"]);
    assert_eq!(
        (release.original_year, release.year),
        (Some(1998), Some(2016))
    );
    assert_eq!(release.disc_titles[1].disc, 2);
    assert_eq!(release.disc_titles[1].title, "Outtakes");
    assert_eq!(release.genres, ["Score", "Ambient"]);
    assert_eq!(release.moods, ["calm"]);
    assert!(release.compilation);
    assert_eq!(songs[3].disc, Some(2));
    assert_eq!(
        demo.album_notes("harbour-lights").as_deref(),
        Some("Made-up words.")
    );
    assert_eq!(demo.album_notes("elbnebel").as_deref(), Some(""));
    assert_eq!(demo.album_notes("nobody"), None);
}

/// Two made-up stations whose addresses lead nowhere.
#[test]
fn the_demo_has_two_internet_radios() {
    let radios = demo().internet_radios();

    assert_eq!(radios.len(), 2);
    assert_ne!(radios[0].id, radios[1].id);
    for radio in &radios {
        assert!(!radio.name.is_empty());
        assert!(radio.stream_url.starts_with("http://radio.invalid/"));
    }
}

/// The history day by day has 90 days behind it, with songs, radio and albums.
#[test]
fn the_diary_has_songs_radio_and_albums() {
    let demo = demo();
    let night = (TODAY + 1) * 86_400 - 1;
    let log = demo.diary(night);

    assert_eq!(log, demo.diary(night));
    assert!(log.windows(2).all(|pair| pair[0].at < pair[1].at));
    let day = |listen: &crate::history::Listen| listen.at.map_or(0, |at| at / 86_400);
    assert_eq!(log.first().map(day), Some(TODAY - 88));
    assert_eq!(log.last().map(day), Some(TODAY));
    assert!(log.iter().any(|listen| listen.radio));
    let album = |run: &[crate::history::Listen]| {
        run.iter()
            .all(|l| !l.radio && l.album_id == run[0].album_id)
    };
    assert!(log.windows(3).any(album));
}

/// Nothing of today was heard later than now.
#[test]
fn the_diarys_today_ends_now() {
    let morning = TODAY * 86_400 + 10 * 3600;
    let log = demo().diary(morning);
    let ends = |listen: &crate::history::Listen| listen.at.unwrap_or(0) + listen.seconds as i64;
    assert!(log.iter().all(|listen| ends(listen) <= morning));
}

/// Stereo `mono` through the sound settings, and how loud that is.
fn lufs(dsp: &DspSettings, mono: &[f32]) -> f32 {
    let mut chain = Chain::new(synth::RATE, Layout::Stereo, dsp);
    let mut input: Vec<f32> = mono.iter().flat_map(|&x| [x, x]).collect();
    let mut out = vec![0.0; input.len()];
    chain.shape(&mut input, &mut []);
    let _ = chain.finish(&mut input, &[], &mut out);

    let mut meter = Meter::new(synth::RATE);
    meter.feed(&out);
    meter.integrated()
}

#[test]
fn a_headphone_curve_leaves_the_songs_as_loud() {
    let bass = (FilterKind::LowShelf, 105.0, 5.5, 0.7);
    let mids = (FilterKind::Peak, 1500.0, -3.0, 1.0);
    let highs = (FilterKind::Peak, 4000.0, 4.0, 2.0);
    let mut dsp = DspSettings {
        hearing: Hearing::Headphones,
        ..DspSettings::default()
    };
    dsp.headphone_curve.preamp_db = -6.0;
    dsp.headphone_curve.filters.bands = [bass, mids, highs]
        .map(|(kind, hz, gain_db, q)| Band {
            kind,
            hz,
            gain_db,
            q,
        })
        .to_vec();

    for (bpm, scale, energy) in [(70.0, "minor", 0.2), (120.0, "major", 0.9)] {
        let song = synth::render(&synth::Spec {
            bpm,
            key: "C".to_string(),
            scale: scale.to_string(),
            energy,
            seconds: 8,
        });
        dsp.headphone_curve.filters.enabled = false;
        let without = lufs(&dsp, &song);
        dsp.headphone_curve.filters.enabled = true;
        let apart = lufs(&dsp, &song) - without;
        assert!(apart.abs() <= 1.0, "{bpm} bpm: {apart:.1} LU");
    }
}
