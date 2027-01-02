//! Against a real Navidrome: the local one of `tools/navidrome.sh`, which also runs these
//! (`tools/navidrome.sh test`). Each test undoes what it changes, except the plays it
//! counts, and no two tests change the same thing: hearts, stars and plays each have an
//! album of their own, playlists a name of their own.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use klang_navidrome::{
    Album, AlbumOrder, Client, Codec, Condition, Config, Delivery, Error, Field, Mark, Markable,
    Op, PlayState, Playback, Rules, Scrobble, Scrobbled, SignInFor, Song, Sort, Value,
};

const URL_VAR: &str = "KLANG_TEST_NAVIDROME_URL";
const USER_VAR: &str = "KLANG_TEST_NAVIDROME_USER";
const PASSWORD_VAR: &str = "KLANG_TEST_NAVIDROME_PASSWORD";
const MUSIC_VAR: &str = "KLANG_TEST_NAVIDROME_MUSIC";

/// The made-up library of the script.
const ALBUMS: usize = 6;
const LONG_ALBUM: &str = "Many Small Things";
const LONG_SONGS: usize = 400;
/// The album only the marking test changes.
const MARKED_ALBUM: &str = "Paper Moons";
/// The album only the scrobble test plays.
const PLAYED_ALBUM: &str = "Glass Rooms";
/// Its songs carry what the two APIs might tell differently; one is taken away for a while.
const ODD_ALBUM: &str = "Odd Ends (Deluxe)";
const TAGGED: &str = "Many Tags (Live)";
const GONE: &str = "Soon Gone";
const GONE_FILE: &str = "Nils Ember/Odd Ends/2.flac";
/// The songs of the long album whose plays two tests count.
const COUNTED: Range<usize> = 10..14;
/// Ids in one ask, as `Library::diary` bundles them.
const BUNDLE: usize = 100;
/// For the server's scanner to see a file come or go.
const SCAN_WAIT: Duration = Duration::from_secs(60);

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
    let url = config.url.clone();
    client.follow_consent(Arc::new(move |_| url.clone()));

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
    assert!(unasked.login_needs_yes(SignInFor::Plays).unwrap().is_some());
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

fn now_s() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since.as_secs() as i64
}

/// A play told later keeps the time it was heard; one of a song there is not is taken
/// without a word, so it is not asked again.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_play_told_later_keeps_its_time() {
    let client = client();
    let songs = ids(&album(&client, LONG_ALBUM).1);
    let mine = songs[COUNTED.end].as_str();
    let at = now_s() - 3600;

    client.scrobble_at(mine, at).unwrap();

    let plays = plays_of(&client, &[mine], at, at);
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert_eq!(client.has_scrobbles(), Ok(true));
    assert_eq!(client.scrobble_at("no-such-song", at), Ok(()));
}

/// The counted plays of `songs` between `from` and `to`, oldest first. Other tests play
/// other songs at the same time.
fn plays_of(client: &Client, songs: &[&str], from: i64, to: i64) -> Vec<Scrobbled> {
    let mut plays = client.scrobbled(from, to).unwrap();
    plays.retain(|play| songs.contains(&play.song_id.as_str()));
    plays.sort_by_key(|play| play.at);
    plays
}

/// What "Looking back" keeps the list by: rows come in the order counted, so a play told
/// late with an old time is behind all there was.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_later_play_is_behind_the_rows_there_were() {
    let client = client();
    let songs = ids(&album(&client, LONG_ALBUM).1);
    let mine = songs[COUNTED.end + 1].as_str();
    let now = now_s();
    client.scrobble_at(mine, now - 60).unwrap();
    let all = || client.scrobbled_since(0, now, 0, &|| true).unwrap();
    let before = all().len();

    // Older than any other play here.
    let old = now - 30 * 24 * 3600;
    client.scrobble_at(mine, old).unwrap();

    // Other tests play other songs at the same time: theirs may be behind it.
    let new = client.scrobbled_since(0, now, before, &|| true).unwrap();
    let told = new
        .iter()
        .any(|play| (play.song_id.as_str(), play.at) == (mine, old));
    assert!(told, "{new:?}");
    assert!(
        client
            .oldest_scrobble()
            .unwrap()
            .is_some_and(|at| at <= old)
    );
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn each_play_is_counted_on_its_own_with_its_time() {
    let client = client();
    let songs = ids(&album(&client, LONG_ALBUM).1);
    let mine = [&songs[COUNTED][0], &songs[COUNTED][1]].map(String::as_str);
    let from = now_s();

    // The same song twice at once, then another.
    for id in [mine[0], mine[0], mine[1]] {
        client.scrobble(id, Scrobble::Played).unwrap();
    }
    client.scrobble(mine[1], Scrobble::NowPlaying).unwrap();
    let to = now_s();

    let plays = plays_of(&client, &mine, from, to);
    let of = |id: &str| plays.iter().filter(|play| play.song_id == id).count();
    assert_eq!((of(mine[0]), of(mine[1])), (2, 1), "{plays:?}");
    assert!(
        plays.iter().all(|play| (from..=to).contains(&play.at)),
        "{plays:?} not in {from}..={to}"
    );
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn from_and_to_cut_the_plays_and_count_themselves() {
    let client = client();
    let songs = ids(&album(&client, LONG_ALBUM).1);
    let mine = [&songs[COUNTED][2], &songs[COUNTED][3]].map(String::as_str);
    let from = now_s();
    client.scrobble(mine[0], Scrobble::Played).unwrap();
    sleep(Duration::from_millis(2100));
    client.scrobble(mine[1], Scrobble::Played).unwrap();

    let all = plays_of(&client, &mine, from, now_s());
    assert_eq!(all.len(), 2, "{all:?}");
    let (first, second) = (all[0].at, all[1].at);
    assert!(second > first, "{all:?}");
    assert_eq!(plays_of(&client, &mine, first, first), all[..1]);
    assert_eq!(plays_of(&client, &mine, second, second), all[1..]);
    assert_eq!(plays_of(&client, &mine, first + 1, second - 1), []);
}

/// The fields in which two songs differ.
fn differences(subsonic: &Song, native: &Song) -> Vec<String> {
    macro_rules! differing {
        ($($field:ident)*) => {{
            // Fails to build when `Song` gets a field this does not compare.
            let Song { $($field: _),* } = subsonic;
            let mut all = Vec::new();
            $(
                if subsonic.$field != native.$field {
                    all.push(format!(
                        "{}: subsonic {:?}, native {:?}",
                        stringify!($field),
                        subsonic.$field,
                        native.$field
                    ));
                }
            )*
            all
        }};
    }
    differing!(
        id title artist album album_id duration_s suffix bit_rate sampling_rate bit_depth
        channels track disc year genre genres artists album_artists contributors works
        movements bpm play_count played starred rating gain cover
    )
}

/// The fields in which the two APIs differ on `wanted`, each with how often and the first
/// song that shows it.
fn compare(client: &Client, wanted: &[&str]) -> BTreeMap<String, (usize, String)> {
    let mut native = HashMap::new();
    for bundle in wanted.chunks(BUNDLE) {
        for song in client.songs_by_id(bundle).unwrap() {
            native.insert(song.id.clone(), song);
        }
    }
    assert_eq!(native.len(), wanted.len());

    // The server tells contributors in no fixed order.
    let sorted = |mut song: Song| {
        song.contributors
            .sort_by(|a, b| (&a.role, &a.person.id).cmp(&(&b.role, &b.person.id)));
        song
    };
    let mut differing: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for id in wanted {
        // Read now: marks and plays may have moved since the list.
        let subsonic = sorted(client.song(id).unwrap());
        for line in differences(&subsonic, &sorted(native[*id].clone())) {
            let field = line.split(':').next().unwrap_or_default().to_string();
            let example = format!("{}: {line}", subsonic.title);
            differing.entry(field).or_insert((0, example)).0 += 1;
        }
    }

    differing
}

/// Every song of the library, from both APIs: they must tell the same.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn many_songs_at_once_are_told_as_one_by_one() {
    let client = client();
    let counted = ids(&album(&client, LONG_ALBUM).1)[COUNTED].to_vec();
    let all: Vec<Song> = albums(&client)
        .iter()
        // Changed by other tests while this one reads.
        .filter(|one| one.name != MARKED_ALBUM && one.name != PLAYED_ALBUM)
        .flat_map(|one| client.album(&one.id).unwrap().1)
        // Other tests count these, or take one away, meanwhile.
        .filter(|song| song.title != GONE && !counted.contains(&song.id))
        .collect();
    let tagged = all.iter().find(|song| song.title == TAGGED).expect(TAGGED);
    client
        .mark(Markable::Song, &tagged.id, Mark::Starred)
        .unwrap();
    client
        .mark(Markable::Song, &tagged.id, Mark::Rated(3))
        .unwrap();
    client.scrobble(&tagged.id, Scrobble::Played).unwrap();

    // What the made music is there for.
    let subsonic = client.song(&tagged.id).unwrap();
    assert_eq!(subsonic.artists.len(), 2, "{subsonic:?}");
    assert_eq!(subsonic.bit_depth, Some(24), "{subsonic:?}");
    assert!(subsonic.gain.is_some(), "{subsonic:?}");
    assert!(!subsonic.contributors.is_empty(), "{subsonic:?}");
    assert!(!subsonic.movements.is_empty(), "{subsonic:?}");

    let wanted = ids(&all);
    let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    // The server hashes pictures for some seconds after a scan: until then a cover's name
    // changes between the two reads.
    let end = Instant::now() + SCAN_WAIT;
    let differing = loop {
        let differing = compare(&client, &wanted);
        if !differing.contains_key("cover") || Instant::now() > end {
            break differing;
        }
        sleep(Duration::from_secs(1));
    };
    client
        .mark(Markable::Song, &tagged.id, Mark::Unstarred)
        .unwrap();
    client
        .mark(Markable::Song, &tagged.id, Mark::Rated(0))
        .unwrap();

    assert!(differing.is_empty(), "of {}: {differing:#?}", wanted.len());
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn all_of_a_long_album_comes_in_one_ask_too() {
    let client = client();
    let songs = ids(&album(&client, LONG_ALBUM).1);
    let asked: Vec<&str> = songs.iter().map(String::as_str).collect();

    let came = client.songs_by_id(&asked).unwrap();

    assert_eq!(came.len(), LONG_SONGS);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_cover_of_a_song_from_the_native_api_is_a_picture() {
    let client = client();
    let dir = tempfile::tempdir().unwrap();
    // One with a picture of its own, one with the album's.
    for (name, title) in [(ODD_ALBUM, TAGGED), ("Neon Harbour", "Night Drive")] {
        let songs = album(&client, name).1;
        let song = songs.iter().find(|song| song.title == title).expect(title);
        // The server hashes an album's picture some seconds after a scan; a song's own
        // picture is named without one.
        let end = Instant::now() + SCAN_WAIT;
        let subsonic = loop {
            let cover = client.song(&song.id).unwrap().cover.expect("a cover");
            if title == TAGGED || cover.contains('_') {
                break cover;
            }
            assert!(Instant::now() < end, "{title}: {cover} never got a hash");
            sleep(Duration::from_secs(1));
        };
        let native = client.songs_by_id(&[&song.id]).unwrap().remove(0);
        let cover = native.cover.expect("a cover");
        assert_eq!(cover, subsonic, "{title}");

        let file = dir.path().join(title);
        client.cover(&cover, 100, &file).unwrap();

        let picture = fs::read(&file).unwrap();
        let magics: [&[u8]; 3] = [b"\xff\xd8\xff", b"\x89PNG", b"RIFF"];
        assert!(
            magics.iter().any(|magic| picture.starts_with(magic)),
            "{cover}: no picture"
        );
    }
}

/// Puts the file back however the test ends.
struct Away {
    file: PathBuf,
    aside: PathBuf,
}

impl Drop for Away {
    fn drop(&mut self) {
        let _ = fs::rename(&self.aside, &self.file);
    }
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_song_that_is_gone_or_never_was() {
    let client = client();
    let found = albums(&client)
        .into_iter()
        .find(|album| album.name == ODD_ALBUM)
        .expect(ODD_ALBUM);
    let songs = client.album(&found.id).unwrap().1;
    let gone = songs.iter().find(|song| song.title == GONE).expect(GONE);
    let kept = songs
        .iter()
        .find(|song| song.title == TAGGED)
        .expect(TAGGED);

    let never = client.songs_by_id(&["no-such-song", &kept.id]).unwrap();
    assert_eq!(ids(&never), std::slice::from_ref(&kept.id));
    assert_eq!(client.songs_by_id(&["no-such-song"]).unwrap(), []);

    client.scrobble(&gone.id, Scrobble::Played).unwrap();
    let music = std::env::var(MUSIC_VAR).expect(MUSIC_VAR);
    let file = PathBuf::from(&music).join(GONE_FILE);
    let aside = PathBuf::from(&music).join("../gone.flac");
    fs::rename(&file, &aside).unwrap();
    let away = Away { file, aside };

    let end = Instant::now() + SCAN_WAIT;
    while client.album(&found.id).unwrap().1.len() == songs.len() {
        assert!(Instant::now() < end, "the server never saw the file go");
        sleep(Duration::from_millis(500));
    }
    let one = client.song(&gone.id).map(|song| song.title);
    let many = client.songs_by_id(&[&gone.id]).unwrap();
    let played = plays_of(&client, &[&gone.id], 0, now_s()).len();
    drop(away);

    // Both ways must say the same of it; up to 0.66 both still tell the song.
    assert_eq!(one.is_ok(), many.len() == 1, "{one:?}, {played} plays");
}
