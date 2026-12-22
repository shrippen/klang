use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use crate::auth;
use crate::http::{Reply, Request, Transport};
use crate::*;

mod albums;
mod playlists;

const PASSWORD: &str = "hunter2-secret";
const USER: &str = "ada";
const JSON: &str = "application/json";

const PING: &str = include_str!("../tests/fixtures/ping.json");
const SONG: &str = include_str!("../tests/fixtures/song.json");
const SEARCH: &str = include_str!("../tests/fixtures/search3.json");
const SEARCH_EMPTY: &str = include_str!("../tests/fixtures/search3-empty.json");
const RANDOM: &str = include_str!("../tests/fixtures/random.json");
const STARRED: &str = include_str!("../tests/fixtures/starred2.json");
const ALBUMS: &str = include_str!("../tests/fixtures/albumlist2.json");
const ALBUM: &str = include_str!("../tests/fixtures/album.json");
const ARTIST: &str = include_str!("../tests/fixtures/artist.json");
const ARTIST_INFO: &str = include_str!("../tests/fixtures/artistinfo2.json");
const TOP_SONGS: &str = include_str!("../tests/fixtures/topsongs.json");
const PLAYLISTS: &str = include_str!("../tests/fixtures/playlists.json");
const PLAYLIST: &str = include_str!("../tests/fixtures/playlist.json");
const LYRICS: &str = include_str!("../tests/fixtures/lyrics.json");
const LYRICS_EMPTY: &str = include_str!("../tests/fixtures/lyrics-empty.json");
const FAILED_AUTH: &str = include_str!("../tests/fixtures/failed-auth.json");
const FAILED_NOT_FOUND: &str = include_str!("../tests/fixtures/failed-notfound.json");
const FAILED_OTHER: &str = include_str!("../tests/fixtures/failed-other.json");

/// Endpoint and query of a request.
type Sent = (String, Vec<(String, String)>);

/// What a fake server answers for an endpoint.
#[derive(Clone)]
struct Answer {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

#[derive(Clone, Default)]
struct Fake {
    routes: Arc<Mutex<HashMap<String, Answer>>>,
    sent: Arc<Mutex<Vec<Sent>>>,
    down: Option<Error>,
}

impl Fake {
    fn route(self, endpoint: &str, status: u16, content_type: &'static str, body: &[u8]) -> Fake {
        let answer = Answer {
            status,
            content_type,
            body: body.to_vec(),
        };
        self.routes
            .lock()
            .unwrap()
            .insert(endpoint.to_string(), answer);

        self
    }

    fn json(self, endpoint: &str, body: &str) -> Fake {
        self.route(endpoint, 200, JSON, body.as_bytes())
    }

    fn client(&self) -> Client {
        let config = Config {
            url: "http://navi.test:4533/".to_string(),
            user: USER.to_string(),
            password: PASSWORD.to_string(),
        };

        Client::with_transport(&config, Box::new(self.clone())).unwrap()
    }

    fn endpoints(&self) -> Vec<String> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .map(|sent| sent.0.clone())
            .collect()
    }

    /// All values of a query parameter of the last request, in order.
    fn params(&self, key: &str) -> Vec<String> {
        let sent = self.sent.lock().unwrap();
        let Some(last) = sent.last() else {
            return Vec::new();
        };

        last.1
            .iter()
            .filter(|pair| pair.0 == key)
            .map(|pair| pair.1.clone())
            .collect()
    }

    /// The value of a query parameter of the last request.
    fn param(&self, key: &str) -> Option<String> {
        let sent = self.sent.lock().unwrap();
        let query = &sent.last()?.1;

        query
            .iter()
            .find(|pair| pair.0 == key)
            .map(|pair| pair.1.clone())
    }
}

impl Transport for Fake {
    fn get(&self, request: &Request) -> Result<Reply, Error> {
        if let Some(error) = &self.down {
            return Err(error.clone());
        }

        let endpoint = request.url.rsplit('/').next().unwrap().to_string();
        let sent = (endpoint.clone(), request.query.clone());
        self.sent.lock().unwrap().push(sent);
        let routes = self.routes.lock().unwrap();
        let Some(answer) = routes.get(&endpoint) else {
            return Ok(Reply {
                status: 404,
                content_type: String::new(),
                body: Box::new(Cursor::new(Vec::new())),
            });
        };

        Ok(Reply {
            status: answer.status,
            content_type: answer.content_type.to_string(),
            body: Box::new(Cursor::new(answer.body.clone())),
        })
    }
}

#[test]
fn token_is_md5_of_password_and_salt() {
    // The example of the Subsonic API documentation.
    assert_eq!(
        auth::token("sesame", "c19b2d"),
        "26719a1196d2a940705a59634eb18eab"
    );
}

#[test]
fn salts_differ_per_call() {
    assert_ne!(auth::salt(), auth::salt());
}

#[test]
fn every_request_carries_the_auth_parameters() {
    let fake = Fake::default().json("ping", PING);
    fake.client().ping().unwrap();

    let salt = fake.param("s").unwrap();
    assert_eq!(fake.param("u").as_deref(), Some(USER));
    assert_eq!(fake.param("t"), Some(auth::token(PASSWORD, &salt)));
    assert_eq!(fake.param("v").as_deref(), Some("1.16.1"));
    assert_eq!(fake.param("c").as_deref(), Some("klang"));
    assert_eq!(fake.param("f").as_deref(), Some("json"));
    assert_eq!(fake.param("p"), None);
    assert!(!fake.param("t").unwrap().contains(PASSWORD));
}

#[test]
fn only_http_addresses_are_taken() {
    let config = |url: &str| Config {
        url: url.to_string(),
        user: USER.to_string(),
        password: PASSWORD.to_string(),
    };

    assert_eq!(Client::new(&config("ftp://x")).err(), Some(Error::BadUrl));
    assert_eq!(Client::new(&config("navi.lan")).err(), Some(Error::BadUrl));
    assert!(Client::new(&config("https://navi.lan/")).is_ok());
}

#[test]
fn song_reads_opensubsonic_fields_and_replay_gain() {
    let fake = Fake::default().json("getSong", SONG);
    let song = fake.client().song("s-1").unwrap();

    assert_eq!(fake.param("id").as_deref(), Some("s-1"));
    assert_eq!(song.id, "s-1");
    assert_eq!(song.title, "Night Drive");
    assert_eq!(song.artist, "Ada Quill");
    assert_eq!(song.album, "Neon");
    assert_eq!(song.album_id, "al-1");
    assert_eq!(song.duration_s, 245);
    assert_eq!(song.suffix, "flac");
    assert_eq!(song.bit_rate, Some(900));
    assert_eq!(song.sampling_rate, Some(44100));
    assert_eq!(song.bit_depth, Some(16));
    assert_eq!(song.channels, Some(2));
    assert_eq!(song.track, Some(3));
    assert_eq!(song.year, Some(2019));
    assert_eq!(song.genre.as_deref(), Some("Synthwave"));
    assert_eq!(song.bpm, Some(118));
    assert_eq!(song.play_count, 12);
    assert_eq!(song.played.as_deref(), Some("2026-11-01T18:22:10Z"));
    assert!(song.starred);
    assert_eq!(song.rating, 4);

    let gain = song.gain.unwrap();
    assert_eq!(gain.track_db, Some(-7.3));
    assert_eq!(gain.album_db, Some(-6.8));
    assert_eq!(gain.track_peak, Some(0.98));
    assert_eq!(gain.album_peak, Some(1.0));
}

#[test]
fn song_reads_people_and_genres() {
    let fake = Fake::default().json("getSong", SONG);
    let song = fake.client().song("s-1").unwrap();

    assert_eq!(song.genres, ["Synthwave", "Electronic"]);
    let names: Vec<&str> = song.artists.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Ada Quill", "Bo Vale"]);
    assert_eq!(song.artists[1].id, "ar-9");
    assert_eq!(song.album_artists.len(), 1);
    assert_eq!(song.contributors.len(), 2);
    assert_eq!(song.contributors[0].role, "producer");
    assert_eq!(song.contributors[0].sub_role, None);
    assert_eq!(song.contributors[0].person.id, "ar-5");
    assert_eq!(song.contributors[1].sub_role.as_deref(), Some("synth"));
    assert_eq!(song.contributors[1].person.name, "Ada Quill");
}

#[test]
fn a_server_without_people_gives_empty_lists() {
    let fake = Fake::default().json("search3", SEARCH);
    let songs = fake.client().search("night", 20).unwrap().songs;

    assert!(songs[1].genres.is_empty());
    assert!(songs[1].artists.is_empty());
    assert!(songs[1].album_artists.is_empty());
    assert!(songs[1].contributors.is_empty());
}

#[test]
fn a_song_kept_before_people_still_loads() {
    let old = r#"{"id":"a","title":"Old","artist":"Ada","album-id":"al","track":3}"#;
    let song: Song = serde_json::from_str(old).unwrap();

    assert_eq!(song.title, "Old");
    assert!(song.artists.is_empty());
    assert!(song.contributors.is_empty());
}

#[test]
fn years_order_sends_the_span() {
    let fake = Fake::default().json("getAlbumList2", ALBUMS);
    fake.client()
        .albums(AlbumOrder::Years(1990, 1999), 5, 0)
        .unwrap();

    assert_eq!(fake.param("type").as_deref(), Some("byYear"));
    assert_eq!(fake.param("fromYear").as_deref(), Some("1990"));
    assert_eq!(fake.param("toYear").as_deref(), Some("1999"));
}

#[test]
fn missing_fields_become_defaults() {
    let fake = Fake::default().json("search3", SEARCH);
    let songs = fake.client().search("night", 20).unwrap().songs;

    assert_eq!(songs.len(), 2);
    assert_eq!(songs[1].id, "s-2");
    assert_eq!(songs[1].gain, None);
    assert_eq!(songs[1].year, None);
    assert_eq!(songs[1].bpm, None);
    assert_eq!(songs[1].bit_rate, None);
    assert_eq!(songs[1].sampling_rate, None);
    assert_eq!(songs[1].bit_depth, None);
    assert_eq!(songs[1].channels, None);
    assert_eq!(songs[1].play_count, 0);
    assert!(!songs[1].starred);
}

#[test]
fn search_finds_songs_albums_and_artists() {
    let fake = Fake::default().json("search3", SEARCH);
    let found = fake.client().search("night", 7).unwrap();

    assert_eq!(fake.param("query").as_deref(), Some("night"));
    for count in ["songCount", "albumCount", "artistCount"] {
        assert_eq!(fake.param(count).as_deref(), Some("7"), "{count}");
    }
    assert_eq!(found.songs.len(), 2);
    assert_eq!(found.albums[0].name, "Night Shift");
    assert_eq!(found.albums[0].artist_id, "ar-7");
    assert_eq!(found.artists[0].name, "Night Ferry");
    assert_eq!(found.artists[0].album_count, 3);
    assert_eq!(found.artists[0].cover.as_deref(), Some("ar-1_0"));
    assert_eq!(found.artists[1].cover, None);
}

#[test]
fn a_search_without_hits_is_empty() {
    let fake = Fake::default().json("search3", SEARCH_EMPTY);
    assert_eq!(fake.client().search("zzz", 7), Ok(Hits::default()));
}

#[test]
fn an_artist_comes_with_their_albums() {
    let fake = Fake::default().json("getArtist", ARTIST);
    let (artist, albums) = fake.client().artist("ar-7").unwrap();

    assert_eq!(fake.param("id").as_deref(), Some("ar-7"));
    assert_eq!(artist.name, "Ada Quill");
    assert_eq!(artist.album_count, 2);
    assert_eq!((artist.starred, artist.rating), (true, 3));
    let names: Vec<&str> = albums.iter().map(|album| album.name.as_str()).collect();
    assert_eq!(names, ["Neon", "Night Shift"]);
}

#[test]
fn artist_info_gives_plain_text_and_similar_artists() {
    let fake = Fake::default().json("getArtistInfo2", ARTIST_INFO);
    let info = fake.client().artist_info("ar-7").unwrap();

    assert_eq!(fake.param("id").as_deref(), Some("ar-7"));
    assert_eq!(info.biography, "Ada Quill is a synth player.");
    let names: Vec<&str> = info.similar.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Bo Vale", "Cy Dune"]);
    assert_eq!(info.similar[0].id, "ar-9");
    assert_eq!(info.similar[0].album_count, 3);
    assert_eq!(info.similar[0].cover.as_deref(), Some("ar-9_0"));
    assert_eq!(info.similar[1].cover, None);
}

#[test]
fn an_artist_without_info_has_none() {
    let fake = Fake::default().json("getArtistInfo2", PING);
    assert_eq!(fake.client().artist_info("ar-7"), Ok(Default::default()));
}

#[test]
fn top_songs_ask_by_name() {
    let fake = Fake::default().json("getTopSongs", TOP_SONGS);
    let songs = fake.client().top_songs("Ada Quill", 10).unwrap();

    assert_eq!(fake.param("artist").as_deref(), Some("Ada Quill"));
    assert_eq!(fake.param("count").as_deref(), Some("10"));
    let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["s-1", "s-8"]);
}

#[test]
fn playlists_give_their_facts() {
    let fake = Fake::default().json("getPlaylists", PLAYLISTS);
    let lists = fake.client().playlists().unwrap();

    assert_eq!(lists.len(), 2);
    assert_eq!(lists[0].name, "Night drives");
    assert_eq!(lists[0].comment, "For the road");
    assert_eq!(lists[0].owner, "ada");
    assert_eq!((lists[0].song_count, lists[0].duration_s), (2, 445));
    assert_eq!(lists[0].cover.as_deref(), Some("pl-1"));
    assert!(!lists[0].readonly);
    assert!(lists[1].readonly);
    assert_eq!(lists[1].cover, None);
}

#[test]
fn no_playlists_is_an_empty_list() {
    let fake = Fake::default().json("getPlaylists", PING);

    assert!(fake.client().playlists().unwrap().is_empty());
}

#[test]
fn a_playlist_comes_with_its_songs_in_order() {
    let fake = Fake::default().json("getPlaylist", PLAYLIST);
    let (list, songs) = fake.client().playlist("pl-1").unwrap();

    assert_eq!(fake.param("id").as_deref(), Some("pl-1"));
    assert_eq!(list.name, "Night drives");
    let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["s-2", "s-1"]);
}

#[test]
fn a_new_playlist_is_made_with_its_songs() {
    let fake = Fake::default().json("createPlaylist", PLAYLIST);
    let ids = ["s-2".to_string(), "s-1".to_string()];
    let list = fake.client().create_playlist("Night drives", &ids).unwrap();

    assert_eq!(fake.endpoints(), ["createPlaylist"]);
    assert_eq!(fake.param("name").as_deref(), Some("Night drives"));
    assert_eq!(fake.params("songId"), ["s-2", "s-1"]);
    assert_eq!(list.id, "pl-1");
}

#[test]
fn songs_are_added_to_a_playlist() {
    let fake = Fake::default().json("updatePlaylist", PING);
    let ids = ["s-2".to_string(), "s-1".to_string()];
    fake.client().add_to_playlist("pl-1", &ids).unwrap();

    assert_eq!(fake.endpoints(), ["updatePlaylist"]);
    assert_eq!(fake.param("playlistId").as_deref(), Some("pl-1"));
    assert_eq!(fake.params("songIdToAdd"), ["s-2", "s-1"]);
}

#[test]
fn random_and_starred_give_songs() {
    let fake = Fake::default()
        .json("getRandomSongs", RANDOM)
        .json("getStarred2", STARRED);
    let client = fake.client();

    let random = client.random(5).unwrap();
    assert_eq!(fake.param("size").as_deref(), Some("5"));
    assert_eq!(random[0].id, "s-9");
    assert_eq!(random[0].genre.as_deref(), Some("Ambient"));

    let starred = client.starred().unwrap();
    assert_eq!(starred.len(), 1);
    assert!(starred[0].starred);
}

#[test]
fn albums_pass_order_count_and_offset() {
    let fake = Fake::default().json("getAlbumList2", ALBUMS);
    let albums = fake
        .client()
        .albums(AlbumOrder::AlphabeticalByName, 2, 10)
        .unwrap();

    assert_eq!(fake.param("type").as_deref(), Some("alphabeticalByName"));
    assert_eq!(fake.param("size").as_deref(), Some("2"));
    assert_eq!(fake.param("offset").as_deref(), Some("10"));
    assert_eq!(albums.len(), 2);
    assert_eq!(albums[0].name, "Neon");
    assert_eq!(albums[0].year, Some(2019));
    assert_eq!(albums[0].song_count, 10);
    assert_eq!(albums[0].duration_s, 2400);
    assert_eq!(albums[0].play_count, 40);
    assert!(albums[0].starred);
    assert_eq!(albums[1].year, None);
    assert!(!albums[1].starred);
}

#[test]
fn album_order_names() {
    let names = [
        (AlbumOrder::Newest, "newest"),
        (AlbumOrder::Recent, "recent"),
        (AlbumOrder::Frequent, "frequent"),
        (AlbumOrder::Random, "random"),
        (AlbumOrder::Starred, "starred"),
    ];
    for (order, name) in names {
        assert_eq!(order.wire(), name);
    }
}

#[test]
fn album_gives_its_songs() {
    let fake = Fake::default().json("getAlbum", ALBUM);
    let (album, songs) = fake.client().album("al-1").unwrap();

    assert_eq!(album.id, "al-1");
    assert_eq!(album.artist, "Ada Quill");
    assert_eq!(
        songs.iter().map(|song| song.track).collect::<Vec<_>>(),
        [Some(3), Some(4)]
    );
    assert_eq!((songs[0].disc, songs[1].disc), (None, Some(2)));
}

#[test]
fn scrobble_tells_now_playing_from_played() {
    let fake = Fake::default().json("scrobble", PING);
    let client = fake.client();

    client.scrobble("s-1", Scrobble::NowPlaying).unwrap();
    assert_eq!(fake.param("submission").as_deref(), Some("false"));
    client.scrobble("s-1", Scrobble::Played).unwrap();
    assert_eq!(fake.param("submission").as_deref(), Some("true"));
}

#[test]
fn hearts_and_stars_go_to_the_server() {
    let fake = ["star", "unstar", "setRating"]
        .iter()
        .fold(Fake::default(), |fake, endpoint| fake.json(endpoint, PING));
    let client = fake.client();

    client.mark(Markable::Song, "s-1", Mark::Starred).unwrap();
    assert_eq!(fake.param("id").as_deref(), Some("s-1"));
    client
        .mark(Markable::Album, "al-1", Mark::Unstarred)
        .unwrap();
    assert_eq!(fake.param("albumId").as_deref(), Some("al-1"));
    assert_eq!(fake.param("id"), None);
    client
        .mark(Markable::Album, "al-1", Mark::Rated(4))
        .unwrap();
    assert_eq!(fake.param("id").as_deref(), Some("al-1"));
    assert_eq!(fake.param("rating").as_deref(), Some("4"));
    client
        .mark(Markable::Artist, "ar-7", Mark::Starred)
        .unwrap();
    assert_eq!(fake.param("artistId").as_deref(), Some("ar-7"));
    client
        .mark(Markable::Artist, "ar-7", Mark::Rated(2))
        .unwrap();
    assert_eq!(fake.param("id").as_deref(), Some("ar-7"));

    assert_eq!(
        fake.endpoints(),
        ["star", "unstar", "setRating", "star", "setRating"]
    );
}

#[test]
fn subsonic_failures_map_to_errors() {
    let ask = |body: &str| Fake::default().json("getSong", body).client().song("x");

    assert_eq!(ask(FAILED_AUTH).err(), Some(Error::Auth));
    assert_eq!(ask(FAILED_NOT_FOUND).err(), Some(Error::NotFound));
    assert_eq!(
        ask(FAILED_OTHER).err(),
        Some(Error::Server {
            code: 10,
            message: "Required parameter is missing".to_string()
        })
    );
}

#[test]
fn http_and_body_problems_map_to_errors() {
    let ask = |status: u16, body: &str| {
        let fake = Fake::default().route("ping", status, JSON, body.as_bytes());
        fake.client().ping().err()
    };

    assert_eq!(ask(401, ""), Some(Error::Auth));
    assert_eq!(ask(403, ""), Some(Error::Auth));
    assert_eq!(ask(404, ""), Some(Error::NotFound));
    assert_eq!(ask(502, ""), Some(Error::Status(502)));
    assert_eq!(ask(200, "<html></html>"), Some(Error::Malformed));
    assert_eq!(
        ask(200, r#"{"subsonic-response":{"status":"failed"}}"#),
        Some(Error::Malformed)
    );
    // A song call without a song is no answer.
    let none = Fake::default().json("getSong", PING).client().song("x");
    assert_eq!(none.err(), Some(Error::Malformed));
}

#[test]
fn transport_failures_pass_through() {
    for error in [Error::Unreachable, Error::TimedOut] {
        let fake = Fake {
            down: Some(error.clone()),
            ..Fake::default()
        };
        assert_eq!(fake.client().ping().err(), Some(error));
    }
}

#[test]
fn no_error_text_carries_secrets() {
    // A server that echoes the credentials in its message.
    let echo = format!(
        r#"{{"subsonic-response":{{"status":"failed","error":{{"code":10,"message":"bad {PASSWORD} for {USER}"}}}}}}"#
    );
    let fake = Fake::default().json("ping", &echo);
    let salt_free = fake.client().ping().err().unwrap();
    let token = |fake: &Fake| fake.param("t").unwrap();
    let salt = |fake: &Fake| fake.param("s").unwrap();

    let errors = [
        salt_free,
        Error::Unreachable,
        Error::TimedOut,
        Error::Auth,
        Error::Status(500),
        Error::Malformed,
        Error::NotFound,
        Error::BadUrl,
    ];
    for error in errors {
        let text = format!("{error} {error:?}");
        for secret in [
            PASSWORD.to_string(),
            token(&fake),
            salt(&fake),
            "navi.test".to_string(),
        ] {
            assert!(!text.contains(&secret), "{text}");
        }
    }
}

#[test]
fn download_writes_the_file_and_reports_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("night.flac");
    let fake = Fake::default().route("download", 200, "audio/flac", b"fLaC-bytes");
    let mut seen = Vec::new();
    fake.client()
        .download_to("s-1", Delivery::Original, &to, &mut |bytes| {
            seen.push(bytes)
        })
        .unwrap();

    assert_eq!(std::fs::read(&to).unwrap(), b"fLaC-bytes");
    assert_eq!(seen, [10], "total bytes after the chunk");
    assert_eq!(fake.endpoints(), ["download"]);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_long_download_reports_after_every_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("night.flac");
    let body = vec![7u8; 150 * 1024];
    let fake = Fake::default().route("download", 200, "audio/flac", &body);
    let mut seen = Vec::new();
    fake.client()
        .download_to("s-1", Delivery::Original, &to, &mut |bytes| {
            seen.push(bytes)
        })
        .unwrap();

    assert_eq!(seen, [64 * 1024, 128 * 1024, 150 * 1024]);
    assert_eq!(std::fs::read(&to).unwrap(), body);
}

#[test]
fn download_falls_back_to_raw_stream() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("night.flac");
    let fake = Fake::default().route("stream", 200, "audio/flac", b"raw");
    fake.client()
        .download_to("s-1", Delivery::Original, &to, &mut |_| {})
        .unwrap();

    assert_eq!(std::fs::read(&to).unwrap(), b"raw");
    assert_eq!(fake.endpoints(), ["download", "stream"]);
    assert_eq!(fake.param("format").as_deref(), Some("raw"));
}

#[test]
fn a_transcode_asks_stream_with_format_and_bitrate() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("night.opus");
    let fake = Fake::default().route("stream", 200, "audio/ogg", b"OggS");
    let delivery = Delivery::Transcoded {
        codec: Codec::Opus,
        max_kbps: 128,
    };
    fake.client()
        .download_to("s-1", delivery, &to, &mut |_| {})
        .unwrap();

    assert_eq!(std::fs::read(&to).unwrap(), b"OggS");
    assert_eq!(fake.endpoints(), ["stream"]);
    assert_eq!(fake.param("id").as_deref(), Some("s-1"));
    assert_eq!(fake.param("format").as_deref(), Some("opus"));
    assert_eq!(fake.param("maxBitRate").as_deref(), Some("128"));
}

#[test]
fn the_original_sends_no_format_or_bitrate() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("night.flac");
    let fake = Fake::default().route("download", 200, "audio/flac", b"fLaC");
    fake.client()
        .download_to("s-1", Delivery::Original, &to, &mut |_| {})
        .unwrap();

    assert_eq!(fake.param("format"), None);
    assert_eq!(fake.param("maxBitRate"), None);
}

#[test]
fn failed_download_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("night.flac");

    let none = Fake::default();
    assert_eq!(
        none.client()
            .download_to("s-1", Delivery::Original, &to, &mut |_| {})
            .err(),
        Some(Error::NotFound)
    );

    // An error document behind a 200 is an error, not a file.
    let document = Fake::default().json("download", FAILED_AUTH);
    assert_eq!(
        document
            .client()
            .download_to("s-1", Delivery::Original, &to, &mut |_| {})
            .err(),
        Some(Error::Auth)
    );

    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn cover_ids_read_and_empty_is_none() {
    let song = Fake::default().json("getSong", SONG).client().song("s-1");
    assert_eq!(song.unwrap().cover.as_deref(), Some("mf-s-1"));

    let (album, songs) = Fake::default()
        .json("getAlbum", ALBUM)
        .client()
        .album("al-1")
        .unwrap();
    assert_eq!(album.cover.as_deref(), Some("al-1"));
    assert_eq!(songs[0].cover.as_deref(), Some("al-1"));
    assert_eq!(songs[1].cover, None);
}

#[test]
fn cover_writes_the_picture_atomically() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("al-1-300");
    let fake = Fake::default().route("getCoverArt", 200, "image/jpeg", b"jpeg-bytes");
    fake.client().cover("al-1", 300, &to).unwrap();

    assert_eq!(std::fs::read(&to).unwrap(), b"jpeg-bytes");
    assert_eq!(fake.endpoints(), ["getCoverArt"]);
    assert_eq!(fake.param("id").as_deref(), Some("al-1"));
    assert_eq!(fake.param("size").as_deref(), Some("300"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn failed_cover_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("al-1-300");

    let none = Fake::default();
    assert_eq!(
        none.client().cover("al-1", 300, &to).err(),
        Some(Error::NotFound)
    );

    // An error document behind a 200 is an error, not a picture.
    let document = Fake::default().json("getCoverArt", FAILED_NOT_FOUND);
    assert_eq!(
        document.client().cover("al-1", 300, &to).err(),
        Some(Error::NotFound)
    );

    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// Of a plain and a timed text the timed one; its offset lets the lines come earlier.
#[test]
fn lyrics_are_the_timed_ones() {
    let fake = Fake::default().json("getLyricsBySongId", LYRICS);
    let lyrics = fake.client().lyrics("s-1").unwrap();

    let at: Vec<_> = lyrics.lines.iter().map(|line| line.at_s).collect();
    assert_eq!(at, [Some(0.0), Some(12.0), Some(17.75)]);
    assert_eq!(lyrics.lines[1].text, "");
    assert_eq!(lyrics.lines[2].text, "Nobody at the wheel");
    assert_eq!(fake.param("id").as_deref(), Some("s-1"));
}

/// Times a server writes into an unsynced text mean nothing.
#[test]
fn plain_lyrics_have_no_times() {
    let body = LYRICS.replace("\"synced\":true", "\"synced\":false");
    let fake = Fake::default().json("getLyricsBySongId", &body);
    let lyrics = fake.client().lyrics("s-1").unwrap();
    assert_eq!(lyrics.lines.len(), 2);

    let one = r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
        {"lang":"xxx","synced":false,"line":[{"start":0,"value":"Words"}]}]}}}"#;
    let fake = Fake::default().json("getLyricsBySongId", one);
    assert_eq!(fake.client().lyrics("s-1").unwrap().lines[0].at_s, None);
}

#[test]
fn no_words_are_no_lyrics() {
    let fake = Fake::default().json("getLyricsBySongId", LYRICS_EMPTY);
    assert_eq!(fake.client().lyrics("s-1").unwrap(), Lyrics::default());

    let blank = r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
        {"lang":"xxx","synced":false,"line":[{"value":" "}]}]}}}"#;
    let fake = Fake::default().json("getLyricsBySongId", blank);
    assert_eq!(fake.client().lyrics("s-1").unwrap(), Lyrics::default());
}
