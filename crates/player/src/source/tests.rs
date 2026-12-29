use std::cell::Cell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use std::time::{Duration, Instant};

use super::*;
use crate::core::{Taste, Wish};
use crate::settings::DjMode;
use crate::testlog::{listen, warnings};

/// Navidrome's "no such item" (code 70) stays a not-found, not a server error.
#[test]
fn navidromes_not_found_is_not_found() {
    assert_eq!(nd(klang_navidrome::Error::NotFound), Error::NotFound);
}

/// The check reads a blank AudioMuse-AI address as "not set up"; opening must too.
#[test]
fn a_blank_audiomuse_address_opens_without_it() {
    let mut settings = Settings::default();
    settings.navidrome.url = "http://music.lan ".into();
    settings.audiomuse.url = "  ".into();
    let servers = Servers::open(&settings).expect("opens");
    assert!(!servers.has_audiomuse());
}

/// Navidrome and AudioMuse-AI on this machine. Navidrome's similar songs are one rated
/// one star (`fit` false) or one never heard; AudioMuse-AI names "s0" to "s49". Every
/// answer waits `delay`. Gives the address and what was asked.
fn servers(fit: bool, delay: Duration) -> (String, Arc<Mutex<Vec<String>>>) {
    fake(Fake {
        fit,
        delay,
        ..Fake::default()
    })
}

/// How the fake servers differ from the usual.
#[derive(Clone, Copy)]
struct Fake {
    fit: bool,
    delay: Duration,
    /// The artist of the song of an id.
    artist: fn(&str) -> String,
    /// Navidrome has none of the songs.
    missing: bool,
    /// How `find_path` is refused: its status and what it says.
    way: (u16, &'static str),
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            fit: false,
            delay: Duration::ZERO,
            artist: str::to_string,
            missing: false,
            way: (200, "[]"),
        }
    }
}

fn fake(how: Fake) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let asked = seen.clone();

    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let asked = asked.clone();
            std::thread::spawn(move || answer(socket, how, &asked));
        }
    });

    (address, seen)
}

fn answer(mut socket: TcpStream, how: Fake, asked: &Mutex<Vec<String>>) {
    let mut from = BufReader::new(&socket);
    let mut line = String::new();
    from.read_line(&mut line).unwrap();
    let mut length = 0;
    for header in from.by_ref().lines().map(Result::unwrap) {
        if header.is_empty() {
            break;
        }
        let header = header.to_ascii_lowercase();
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut form = vec![0; length];
    from.read_exact(&mut form).unwrap();
    let form = String::from_utf8(form).unwrap();
    let target = line.split(' ').nth(1).unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut params = form.split('&').chain(query.split('&'));
    let id = params.find_map(|part| part.strip_prefix("id="));
    let id = id.unwrap_or("");
    asked.lock().unwrap().push(format!("{path} {id}"));
    let (status, body) = replied(how, path, id);

    std::thread::sleep(how.delay);
    let reply = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    // The asker may have given up.
    let _ = socket.write_all(reply.as_bytes());
}

/// The status and body for the call `path` about `id`.
fn replied(how: Fake, path: &str, id: &str) -> (u16, String) {
    let navidrome = |what: String| format!(r#"{{"subsonic-response":{{"status":"ok",{what}}}}}"#);
    let song = |id: &str| format!(r#"{{"id":"{id}","artist":"{}"}}"#, (how.artist)(id));
    let body = match path {
        "/api/find_path" => return (how.way.0, how.way.1.to_string()),
        "/api/similar_tracks" => {
            // Farther the later, so a walk has somewhere to go.
            let near =
                (0..50).map(|n| format!(r#"{{"item_id":"s{n}","distance":0.{:02}}}"#, n + 1));
            format!("[{}]", near.collect::<Vec<_>>().join(","))
        }
        "/rest/getSimilarSongs2" => {
            let rating = if how.fit { 0 } else { 1 };
            navidrome(format!(
                r#""similarSongs2":{{"song":[{{"id":"n","userRating":{rating}}}]}}"#
            ))
        }
        "/rest/getArtist" => navidrome(
            r#""artist":{"id":"ar","name":"Air","album":[{"id":"al1"},{"id":"al2"}]}"#.into(),
        ),
        "/rest/getAlbum" => navidrome(format!(
            r#""album":{{"id":"{id}","song":[{}]}}"#,
            song(&format!("{id}-1"))
        )),
        _ if how.missing => {
            r#"{"subsonic-response":{"status":"failed","error":{"code":70}}}"#.into()
        }
        _ => navidrome(format!(r#""song":{}"#, song(id))),
    };
    (200, body)
}

fn opened(address: &str) -> Servers {
    let mut settings = Settings::default();
    settings.navidrome.url = address.into();
    settings.audiomuse.url = address.into();
    Servers::open(&settings).unwrap()
}

/// A wish of the DJ `mode` to follow the song "like".
fn wished(mode: DjMode, taste: Taste) -> Wish {
    let song = |id: &str| Song {
        id: id.into(),
        ..Song::default()
    };
    Wish {
        mode,
        like: Song {
            year: Some(1990),
            ..song("like")
        },
        after: song("after"),
        taste,
    }
}

/// The ids of the songs for the DJ, asked with `time` to spare.
fn company(address: &str, taste: &Taste, time: Duration, wanted: &dyn Fn() -> bool) -> Vec<String> {
    let wish = wished(DjMode::Discover, taste.clone());
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + time,
        wanted,
    };
    let songs = opened(address).company(&search).unwrap_or_default();
    songs.into_iter().map(|song| song.id).collect()
}

const PLENTY: Duration = Duration::from_secs(10);

fn count(asked: &Mutex<Vec<String>>, path: &str) -> usize {
    let asked = asked.lock().unwrap();
    asked.iter().filter(|one| one.starts_with(path)).count()
}

#[test]
fn audiomuse_is_asked_where_navidrome_holds_nothing_fit() {
    let (address, asked) = servers(true, Duration::ZERO);
    let found = company(&address, &Taste::default(), PLENTY, &|| true);
    assert_eq!(found, ["n"]);
    assert_eq!(count(&asked, "/api/"), 0);

    let (address, asked) = servers(false, Duration::ZERO);
    let found = company(&address, &Taste::default(), PLENTY, &|| true);
    assert_eq!(found.first().map(String::as_str), Some("s0"));
    assert_eq!(count(&asked, "/api/"), 1);
}

#[test]
fn only_a_few_songs_are_looked_up_and_none_known() {
    let (address, asked) = servers(false, Duration::ZERO);
    let found = company(&address, &Taste::knowing(&["s0", "s1"]), PLENTY, &|| true);

    assert_eq!(found.len(), 10);
    assert_eq!(found[0], "s2");
    assert_eq!(count(&asked, "/rest/getSong "), 10);
}

#[test]
fn the_time_limit_holds_for_both_servers_together() {
    let (address, asked) = servers(false, Duration::from_secs(5));
    let start = Instant::now();
    company(
        &address,
        &Taste::default(),
        Duration::from_millis(500),
        &|| true,
    );

    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(count(&asked, "/api/"), 0);
}

#[test]
fn a_question_no_longer_wanted_is_not_carried_on() {
    let (address, asked) = servers(false, Duration::ZERO);
    let calls = Cell::new(0);
    // Wanted for the first request only.
    let once = || {
        calls.set(calls.get() + 1);
        calls.get() == 1
    };
    company(&address, &Taste::default(), PLENTY, &once);

    assert_eq!(asked.lock().unwrap().len(), 1, "{asked:?}");
}

/// Asks as the DJ `mode` does.
fn ask_as(address: &str, mode: DjMode) {
    let wish = wished(mode, Taste::default());
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + PLENTY,
        wanted: &|| true,
    };
    let _ = opened(address).company(&search);
}

/// One fitting song is enough; where none fits, more are looked up, but not all.
#[test]
fn a_mode_looks_up_as_many_songs_as_it_needs() {
    for (mode, lookups) in [
        (DjMode::Similar, 1),
        (DjMode::Mood, 3),
        (DjMode::SameTime, 30),
    ] {
        let (address, asked) = servers(false, Duration::ZERO);
        ask_as(&address, mode);

        assert_eq!(count(&asked, "/rest/getSong "), lookups, "{mode:?}");
        assert_eq!(count(&asked, "/rest/getSimilarSongs2"), 0);
    }
}

#[test]
fn the_same_artist_is_searched_for_at_navidrome() {
    let (address, asked) = servers(false, Duration::ZERO);
    let mut wish = wished(DjMode::SameArtist, Taste::default());
    wish.like.artist = "Ada".into();
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + PLENTY,
        wanted: &|| true,
    };
    opened(&address).company(&search).unwrap();

    assert_eq!(count(&asked, "/rest/search3"), 1);
    assert_eq!(count(&asked, "/api/"), 0);
}

/// AudioMuse-AI's answer here is none klang reads: Navidrome's sonic path is asked.
#[test]
fn a_bridge_without_a_way_of_audiomuse_asks_navidrome() {
    let (address, asked) = servers(false, Duration::ZERO);
    ask_as(&address, DjMode::Bridge);

    assert_eq!(count(&asked, "/rest/findSonicPath"), 1);
}

/// Three that fit are no visit where the artist repeats: more are looked up.
#[test]
fn a_mood_looks_on_while_one_artist_fills_the_run() {
    let (address, asked) = fake(Fake {
        artist: |id| match id {
            "s3" => "two".into(),
            "s4" => "three".into(),
            _ => "one".into(),
        },
        ..Fake::default()
    });
    ask_as(&address, DjMode::Mood);

    assert_eq!(count(&asked, "/rest/getSong "), 5);
}

/// An instance without `find_path`: klang walks, six requests of 300 ms each.
fn walking() -> Fake {
    Fake {
        delay: Duration::from_millis(300),
        way: (404, "<html></html>"),
        ..Fake::default()
    }
}

#[test]
fn the_time_limit_holds_for_a_whole_walk() {
    let (address, asked) = fake(walking());
    let wish = wished(DjMode::Bridge, Taste::default());
    let start = Instant::now();
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: start + Duration::from_millis(800),
        wanted: &|| true,
    };
    let _ = opened(&address).company(&search);

    assert!(
        start.elapsed() < Duration::from_millis(1500),
        "{:?}",
        start.elapsed()
    );
    assert!(count(&asked, "/api/similar_tracks") <= 2, "{asked:?}");
}

#[test]
fn an_unwanted_walk_is_not_carried_on() {
    let (address, asked) = fake(Fake {
        delay: Duration::ZERO,
        ..walking()
    });
    let calls = Cell::new(0);
    // Wanted for `find_path` and the pool.
    let twice = || {
        calls.set(calls.get() + 1);
        calls.get() <= 2
    };
    let wish = wished(DjMode::Bridge, Taste::default());
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + PLENTY,
        wanted: &twice,
    };
    let _ = opened(&address).company(&search);

    assert_eq!(asked.lock().unwrap().len(), 2, "{asked:?}");
}

#[test]
fn a_way_audiomuse_fails_to_give_is_logged() {
    listen();
    let (address, _) = fake(Fake {
        way: (502, "[]"),
        ..Fake::default()
    });
    ask_as(&address, DjMode::Bridge);

    let warned = warnings();
    assert!(
        warned.iter().any(|line| line.contains("HTTP 502")),
        "{warned:?}"
    );
    assert!(
        !warned.iter().any(|line| line.contains(&address)),
        "{warned:?}"
    );
}

/// "Air" as a text finds many others: the artist's own albums are asked.
#[test]
fn the_same_artist_is_taken_from_their_albums() {
    let (address, asked) = fake(Fake {
        artist: |_| "Air".into(),
        ..Fake::default()
    });
    let mut wish = wished(DjMode::SameArtist, Taste::knowing(&["al1-1"]));
    wish.like.artist = "Air".into();
    wish.like.artists = vec![klang_navidrome::Person {
        id: "ar".into(),
        name: "Air".into(),
    }];
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + PLENTY,
        wanted: &|| true,
    };
    let songs = opened(&address).company(&search).unwrap();

    assert!(songs.iter().any(|song| song.id == "al2-1"), "{songs:?}");
    assert_eq!(count(&asked, "/rest/search3"), 0);
    assert_eq!(count(&asked, "/rest/getAlbum "), 2);
}

/// Songs Navidrome no longer has are requests all the same.
#[test]
fn missing_songs_count_against_the_lookups() {
    for (mode, lookups) in [(DjMode::Discover, 10), (DjMode::SameTime, 30)] {
        let (address, asked) = fake(Fake {
            missing: true,
            ..Fake::default()
        });
        ask_as(&address, mode);

        assert_eq!(count(&asked, "/rest/getSong "), lookups, "{mode:?}");
    }
}

#[test]
fn a_bridge_no_longer_wanted_is_no_fault_of_audiomuse() {
    listen();
    let (address, _) = fake(walking());
    let calls = Cell::new(0);
    let once = || {
        calls.set(calls.get() + 1);
        calls.get() == 1
    };
    let wish = wished(DjMode::Bridge, Taste::default());
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + PLENTY,
        wanted: &once,
    };
    let _ = opened(&address).company(&search);

    assert_eq!(warnings(), Vec::<String>::new());
}

#[test]
fn the_same_time_is_not_asked_for_without_a_year() {
    let (address, asked) = servers(false, Duration::ZERO);
    let mut wish = wished(DjMode::SameTime, Taste::default());
    wish.like.year = None;
    let search = Search {
        wish: &wish,
        day: 21_000,
        until: Instant::now() + PLENTY,
        wanted: &|| true,
    };
    opened(&address).company(&search).unwrap();

    assert_eq!(*asked.lock().unwrap(), Vec::<String>::new());
}
