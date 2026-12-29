//! Against a real Navidrome: the local one of `tools/navidrome.sh`, which also runs these
//! (`tools/navidrome.sh test`). Each test undoes what it changes, except the plays it
//! counts, and no two tests change the same thing: hearts, stars and plays each have an
//! album of their own, playlists a name of their own.

use std::collections::HashMap;
use std::fs;

use klang_navidrome::{
    Album, AlbumOrder, Client, Codec, Condition, Config, Delivery, Error, Field, Mark, Markable,
    Op, PlayState, Playback, Rules, Scrobble, Song, Sort, Value,
};

const URL_VAR: &str = "KLANG_TEST_NAVIDROME_URL";
const USER_VAR: &str = "KLANG_TEST_NAVIDROME_USER";
const PASSWORD_VAR: &str = "KLANG_TEST_NAVIDROME_PASSWORD";

/// The made-up library of the script.
const ALBUMS: usize = 5;
const LONG_ALBUM: &str = "Many Small Things";
const LONG_SONGS: usize = 400;
/// The album only the marking test changes.
const MARKED_ALBUM: &str = "Paper Moons";
/// The album only the scrobble test plays.
const PLAYED_ALBUM: &str = "Glass Rooms";

fn config() -> Config {
    let var = |name: &str| {
        std::env::var(name)
            .unwrap_or_else(|_| panic!("{name} is not set: run `tools/navidrome.sh test`"))
    };

    Config {
        url: var(URL_VAR),
        user: var(USER_VAR),
        password: var(PASSWORD_VAR),
    }
}

/// The test server speaks http only: its sign-in is said yes to.
fn allowed(config: &Config) -> Client {
    let client = Client::new(config).unwrap();
    client.allow_plain_login(&config.url);

    client
}

fn client() -> Client {
    allowed(&config())
}

fn albums(client: &Client) -> Vec<Album> {
    client
        .albums(AlbumOrder::AlphabeticalByName, 50, 0)
        .unwrap()
}

/// An album of the library with its songs.
fn album(client: &Client, name: &str) -> (Album, Vec<Song>) {
    let found = albums(client)
        .into_iter()
        .find(|album| album.name == name)
        .unwrap_or_else(|| panic!("no album {name}"));

    client.album(&found.id).unwrap()
}

fn ids(songs: &[Song]) -> Vec<String> {
    songs.iter().map(|song| song.id.clone()).collect()
}

/// Deletes its playlist when the test ends, however it ends.
struct Scratch<'a> {
    client: &'a Client,
    id: String,
}

impl Drop for Scratch<'_> {
    fn drop(&mut self) {
        let _ = self.client.delete_playlist(&self.id);
    }
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn login_works_and_a_wrong_password_is_refused() {
    client().ping().unwrap();

    let wrong = Config {
        password: "wrong".to_string(),
        ..config()
    };
    assert_eq!(Client::new(&wrong).unwrap().ping(), Err(Error::Auth));
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn albums_and_songs_are_listed() {
    let client = client();
    assert_eq!(albums(&client).len(), ALBUMS);

    let (found, songs) = album(&client, "Slow Orchard");
    assert_eq!(found.artist, "The Lanterns");
    assert_eq!(songs.len(), 5);
    assert_eq!(client.song(&songs[0].id).unwrap().title, "Windfall");
    assert_eq!(album(&client, LONG_ALBUM).1.len(), LONG_SONGS);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_other_reads_answer() {
    let client = client();
    let (found, songs) = album(&client, "Neon Harbour");

    let hits = client.search("Night Drive", 10).unwrap();
    assert_eq!(
        hits.songs.first().map(|song| &song.title),
        Some(&songs[0].title)
    );

    let (artist, of_artist) = client.artist(&found.artist_id).unwrap();
    assert_eq!(artist.name, "Ada Quill");
    assert_eq!(of_artist.len(), 2);

    client.artist_info(&found.artist_id).unwrap();
    client.top_songs("Ada Quill", 5).unwrap();
    client.playlists().unwrap();
    client.starred().unwrap();
    client.lyrics(&songs[0].id).unwrap();
    assert_eq!(client.random(3).unwrap().len(), 3);
    assert_eq!(client.genres().unwrap().len(), 3);

    // Parameters only some orders have.
    let years = client.albums(AlbumOrder::Years(2001, 2004), 10, 0).unwrap();
    assert_eq!(years.len(), 2);
    let folk = client
        .albums(AlbumOrder::Genre("Folk".to_string()), 10, 0)
        .unwrap();
    assert_eq!(folk.len(), 1);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn hearts_and_stars_are_set_and_read_back() {
    let client = client();
    let (found, songs) = album(&client, MARKED_ALBUM);
    let song = &songs[0].id;

    client.mark(Markable::Song, song, Mark::Starred).unwrap();
    client.mark(Markable::Song, song, Mark::Rated(4)).unwrap();
    client
        .mark(Markable::Album, &found.id, Mark::Starred)
        .unwrap();
    client
        .mark(Markable::Artist, &found.artist_id, Mark::Starred)
        .unwrap();

    let marked = client.song(song).unwrap();
    assert!(marked.starred);
    assert_eq!(marked.rating, 4);
    assert!(client.album(&found.id).unwrap().0.starred);
    assert!(client.artist(&found.artist_id).unwrap().0.starred);
    assert!(client.starred().unwrap().iter().any(|hit| &hit.id == song));

    client.mark(Markable::Song, song, Mark::Unstarred).unwrap();
    client.mark(Markable::Song, song, Mark::Rated(0)).unwrap();
    client
        .mark(Markable::Album, &found.id, Mark::Unstarred)
        .unwrap();
    client
        .mark(Markable::Artist, &found.artist_id, Mark::Unstarred)
        .unwrap();

    let cleared = client.song(song).unwrap();
    assert!(!cleared.starred);
    assert_eq!(cleared.rating, 0);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_song_moves_in_a_playlist_of_400() {
    let client = client();
    let mut order = ids(&album(&client, LONG_ALBUM).1);
    let name = format!("klang-test-long-{}", std::process::id());

    let made = client.create_playlist(&name, &order).unwrap();
    let scratch = Scratch {
        client: &client,
        id: made.id.clone(),
    };
    assert_eq!(made.song_count as usize, LONG_SONGS);

    let renamed = format!("{name} renamed");
    client.rename_playlist(&scratch.id, &renamed).unwrap();

    let moved = order.remove(LONG_SONGS - 1);
    order.insert(1, moved);
    client.set_playlist_songs(&scratch.id, &order).unwrap();

    let (list, songs) = client.playlist(&scratch.id).unwrap();
    assert_eq!(list.name, renamed);
    assert_eq!(ids(&songs), order);

    drop(scratch);
    assert!(
        client
            .playlists()
            .unwrap()
            .iter()
            .all(|list| list.id != made.id)
    );
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn songs_are_added_to_and_removed_from_a_playlist() {
    let client = client();
    let songs = ids(&album(&client, "Slow Orchard").1);
    let name = format!("klang-test-short-{}", std::process::id());

    let made = client.create_playlist(&name, &songs[..2]).unwrap();
    let scratch = Scratch {
        client: &client,
        id: made.id,
    };
    client.add_to_playlist(&scratch.id, &songs[2..]).unwrap();
    client.remove_from_playlist(&scratch.id, &[0, 2]).unwrap();

    let left = ids(&client.playlist(&scratch.id).unwrap().1);
    assert_eq!(left, [&songs[1], &songs[3], &songs[4]].map(String::clone));
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn cover_original_and_transcode_arrive() {
    let client = client();
    let (found, songs) = album(&client, "Neon Harbour");
    let dir = tempfile::tempdir().unwrap();

    let cover = dir.path().join("cover");
    client
        .cover(found.cover.as_deref().unwrap(), 200, &cover)
        .unwrap();
    let picture = fs::read(&cover).unwrap();
    // JPEG, PNG or WebP, whatever the server scales to.
    let magics: [&[u8]; 3] = [b"\xff\xd8\xff", b"\x89PNG", b"RIFF"];
    assert!(magics.iter().any(|magic| picture.starts_with(magic)));

    let transcoded = Delivery::Transcoded {
        codec: Codec::Opus,
        max_kbps: 128,
    };
    let mut sizes = HashMap::new();
    for (delivery, magic) in [(Delivery::Original, b"fLaC"), (transcoded, b"OggS")] {
        let file = dir.path().join("song");
        let mut reported = 0;
        client
            .download_to(&songs[0].id, delivery, &file, &mut |bytes| reported = bytes)
            .unwrap();
        let bytes = fs::read(&file).unwrap();
        assert_eq!(&bytes[..4], magic);
        assert_eq!(bytes.len() as u64, reported);
        sizes.insert(magic, bytes.len());
    }
    assert_ne!(sizes[b"fLaC"], sizes[b"OggS"]);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_scrobble_counts_a_play() {
    let client = client();
    let song = album(&client, PLAYED_ALBUM).1.remove(0);
    let before = client.song(&song.id).unwrap().play_count;

    client.scrobble(&song.id, Scrobble::NowPlaying).unwrap();
    client.scrobble(&song.id, Scrobble::Played).unwrap();

    // Plays cannot be taken back through the API; the test only counts upwards.
    assert_eq!(client.song(&song.id).unwrap().play_count, before + 1);
}

fn condition(field: Field, op: Op, value: Value, to: Option<u32>) -> Condition {
    Condition {
        field,
        op,
        value,
        to,
    }
}

fn rules(conditions: Vec<Condition>) -> Rules {
    Rules {
        conditions,
        ..Rules::default()
    }
}

/// A field the server does not know leaves its list empty, without a word: each one klang
/// offers must find songs. Not here: stars and hearts (other tests set them) and BPM (the
/// made-up music has none).
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn each_rule_finds_songs_on_the_server() {
    let client = client();
    let text = |value: &str| Value::Text(value.to_string());
    let found = [
        condition(Field::Genre, Op::Is, text("Folk"), None),
        condition(Field::Genre, Op::IsNot, text("Folk"), None),
        condition(Field::Year, Op::Range, Value::Number(2001), Some(2004)),
        condition(Field::Year, Op::AtLeast, Value::Number(2015), None),
        condition(Field::Year, Op::AtMost, Value::Number(1998), None),
        condition(Field::Artist, Op::Contains, text("Quill"), None),
        condition(Field::Artist, Op::Is, text("Mira Voss"), None),
        condition(Field::Album, Op::Contains, text("Moon"), None),
        condition(Field::Album, Op::Is, text("Paper Moons"), None),
        condition(Field::Title, Op::Contains, text("Light"), None),
        condition(Field::Loved, Op::Is, Value::Flag(false), None),
        condition(
            Field::LastPlayed,
            Op::NotInTheLast,
            Value::Number(365),
            None,
        ),
        condition(Field::PlayCount, Op::LessThan, Value::Number(1), None),
        condition(Field::Added, Op::InTheLast, Value::Number(30), None),
    ];

    for one in found {
        let made = client.create_smart("Live smart field", &rules(vec![one.clone()]));
        let scratch = Scratch {
            client: &client,
            id: made.unwrap(),
        };

        let songs = client.playlist(&scratch.id).unwrap().1;
        assert!(!songs.is_empty(), "{one:?}");
    }
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_smart_playlist_is_made_changed_renamed_and_read_back() {
    let client = client();
    let genre = |name: &str| condition(Field::Genre, Op::Is, Value::Text(name.to_string()), None);
    let folk = Rules {
        sort: Sort::Title,
        limit: Some(3),
        ..rules(vec![genre("Folk")])
    };
    let scratch = Scratch {
        client: &client,
        id: client.create_smart("Live smart", &folk).unwrap(),
    };
    let listed = || {
        let all = client.playlists().unwrap();
        all.into_iter().find(|list| list.id == scratch.id).unwrap()
    };

    // Filled already: the lists count its songs.
    assert_eq!(listed().song_count, 3);
    assert!(listed().readonly);
    assert_eq!(client.smart_list(&scratch.id).unwrap().rules, Some(folk));

    let ambient = rules(vec![
        genre("Ambient"),
        condition(Field::Year, Op::AtMost, Value::Number(2015), None),
    ]);
    client
        .update_smart(&scratch.id, "Live smart two", &ambient)
        .unwrap();
    assert_eq!(client.playlist(&scratch.id).unwrap().1.len(), 3);

    client
        .rename_playlist(&scratch.id, "Live smart three")
        .unwrap();
    let read = client.smart_list(&scratch.id).unwrap();
    assert_eq!(read.name, "Live smart three");
    assert_eq!(read.rules, Some(ambient));
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn rules_need_the_password_and_a_plain_list_has_none() {
    let client = client();
    client.check_rules_access().unwrap();
    let unasked = Client::new(&config()).unwrap();
    assert!(unasked.login_needs_yes().unwrap().is_some());
    assert_eq!(unasked.check_rules_access(), Err(Error::PlainLogin));
    let wrong = Config {
        password: "wrong".to_string(),
        ..config()
    };
    assert_eq!(allowed(&wrong).check_rules_access(), Err(Error::Auth));

    let plain = client.create_playlist("Live smart plain", &[]).unwrap();
    let scratch = Scratch {
        client: &client,
        id: plain.id,
    };
    assert_eq!(client.smart_list(&scratch.id).unwrap().rules, None);
    let written = client.update_smart(
        &scratch.id,
        "x",
        &rules(vec![condition(
            Field::Genre,
            Op::Is,
            Value::Text("Folk".into()),
            None,
        )]),
    );
    assert_eq!(written, Err(Error::ForeignRules));
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_play_queue_is_kept_with_its_place_and_device() {
    let client = client();
    // More ids than fit into an address.
    let (_, songs) = album(&client, LONG_ALBUM);
    let ids = ids(&songs);
    client
        .save_play_queue(&ids, Some(&ids[7]), 0.5, "test")
        .unwrap();

    let kept = client.play_queue().unwrap().expect("a queue");
    assert_eq!(kept.songs.len(), LONG_SONGS);
    assert_eq!(kept.current.as_deref(), Some(ids[7].as_str()));
    assert_eq!(kept.position_s, 0.5);
    assert_eq!(kept.changed_by, "klang (test)");
    assert!(!kept.changed.is_empty());
}

/// A report to the end of a song counts no play: that stays the scrobble's.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn playback_reports_are_taken_and_count_nothing() {
    let client = client();
    assert_eq!(client.reports_playback(), Ok(true));
    let song = album(&client, "Slow Orchard").1.remove(0);
    let before = client.song(&song.id).unwrap().play_count;

    for state in [PlayState::Playing, PlayState::Paused, PlayState::Stopped] {
        let playback = Playback {
            id: song.id.clone(),
            state,
            position_s: f64::from(song.duration_s),
            rate: 1.0,
        };
        client.report_playback(&playback, "klang-test").unwrap();
    }

    assert_eq!(client.song(&song.id).unwrap().play_count, before);
}
