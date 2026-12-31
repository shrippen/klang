//! klang's own search over the names it keeps, against a Navidrome on this machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::*;
use crate::namelist::Renewed;

/// What the fake Navidrome has and does.
#[derive(Default)]
struct Server {
    /// (id, title) of every song.
    songs: Vec<(String, String)>,
    scan: String,
    /// A scan runs: the count of getScanStatus is then how far it got.
    scanning: bool,
    down: bool,
    /// Every page begins at the start, whatever is asked.
    no_offsets: bool,
    /// So many of the next pages of the whole list fail.
    fail_pages: usize,
    /// Every page of the whole list takes this long.
    page_delay: Duration,
    /// The ids of the songs with a heart.
    hearts: Vec<String>,
    stars_delay: Duration,
    stars_asked: usize,
    /// The sign-in is refused for every call whose request line holds this.
    refuses: Option<&'static str>,
    /// Calls refused so far, and all calls.
    refused: usize,
    calls: Vec<String>,
    /// The query of every `search3`.
    searched: Vec<String>,
}

type Shared = Arc<Mutex<Server>>;

fn serve(songs: &[(&str, &str)]) -> (String, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let songs = songs
        .iter()
        .map(|(id, title)| (id.to_string(), title.to_string()));
    let server = Arc::new(Mutex::new(Server {
        songs: songs.collect(),
        scan: "monday".into(),
        ..Server::default()
    }));

    let shared = server.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            answer(socket, &shared);
        }
    });

    (address, server)
}

fn answer(mut socket: TcpStream, server: &Shared) {
    let mut from = BufReader::new(&socket);
    let mut line = String::new();
    from.read_line(&mut line).unwrap();
    let mut length = 0;
    for header in from.by_ref().lines().map(Result::unwrap) {
        if header.is_empty() {
            break;
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut form = vec![0; length];
    from.read_exact(&mut form).unwrap();
    let form = String::from_utf8(form).unwrap();

    let (status, body, delay) = {
        let mut server = server.lock().unwrap();
        let listing = line.contains("search3") && form.contains("query=&");
        let delay = if listing {
            server.page_delay
        } else if line.contains("getStarred2") {
            server.stars_asked += 1;
            server.stars_delay
        } else {
            Duration::ZERO
        };
        let (status, body) = replied(&line, &form, &mut server);
        (status, body, delay)
    };
    std::thread::sleep(delay);
    let reply = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(reply.as_bytes());
}

fn replied(line: &str, form: &str, server: &mut Server) -> (u16, String) {
    server.calls.push(line.to_string());
    if server.refuses.is_some_and(|what| line.contains(what)) {
        server.refused += 1;
        // Subsonic code 40: wrong user name or password.
        let failed = json!({"status": "failed", "error": {"code": 40, "message": "no"}});
        return (200, json!({"subsonic-response": failed}).to_string());
    }
    if server.down {
        return (500, String::new());
    }
    let param = |name: &str| {
        let mut params = form.split('&').filter_map(|part| part.split_once('='));
        params.find(|(key, _)| *key == name).map(|(_, value)| value)
    };
    let number = |name: &str| param(name).and_then(|value| value.parse::<usize>().ok());

    let what = if line.contains("getScanStatus") {
        // As Navidrome 0.64 answers: `count` is all songs it holds, else, while
        // `scanning`, those the scan has passed.
        let count = if server.scanning {
            1
        } else {
            server.songs.len()
        };
        json!({"scanStatus": {
            "scanning": server.scanning, "count": count, "lastScan": server.scan,
        }})
    } else if line.contains("search3") {
        // Only one word without spaces or umlauts is typed here.
        let query = param("query").unwrap_or_default().to_lowercase();
        server.searched.push(query.clone());
        if query.is_empty() && server.fail_pages > 0 {
            server.fail_pages -= 1;
            return (500, String::new());
        }
        let from = number("songOffset").filter(|_| !server.no_offsets);
        let songs = server.songs.iter();
        let songs: Vec<Value> = songs
            .filter(|(_, title)| title.to_lowercase().contains(&query))
            .skip(from.unwrap_or(0))
            .take(number("songCount").unwrap_or(0))
            .map(|(id, title)| json!({"id": id, "title": title}))
            .collect();
        json!({"searchResult3": {"song": songs}})
    } else if line.contains("getStarred2") {
        let songs: Vec<Value> = server.hearts.iter().map(|id| json!({"id": id})).collect();
        json!({"starred2": {"song": songs}})
    } else {
        json!({})
    };
    let mut answer = json!({"status": "ok"});
    for (key, value) in what.as_object().unwrap() {
        answer[key] = value.clone();
    }

    (200, json!({"subsonic-response": answer}).to_string())
}

/// A library of `user` at `address`, its cache in `dir`.
fn opened(dir: &Path, address: &str, user: &str) -> Library {
    let mut settings = Settings::default();
    settings.navidrome.url = address.into();
    settings.navidrome.user = user.into();
    Library::open(&settings, dir, dir.join("history.yaml")).unwrap()
}

/// What the thread of `keep_names` does when it looks.
fn renew(library: &Library) {
    library.names.renew(library.source().unwrap(), &|| true);
}

fn ids(library: &Library, text: &str) -> Vec<String> {
    let hits = library.search(text, 12).unwrap();
    hits.songs.into_iter().map(|song| song.id).collect()
}

/// Requests for the whole list: a `search3` for nothing.
fn listings(server: &Shared) -> usize {
    let server = server.lock().unwrap();
    server.searched.iter().filter(|q| q.is_empty()).count()
}

const SONGS: [(&str, &str); 2] = [("a", "Nebelhorn"), ("b", "Hafen")];

#[test]
fn without_the_list_the_server_searches_and_with_it_typos_are_found() {
    let dir = tempfile::tempdir().unwrap();
    let (address, _server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    assert_eq!(ids(&library, "nebel"), ["a"]);
    assert!(ids(&library, "nebelhrn").is_empty());

    renew(&library);

    assert_eq!(ids(&library, "nebelhrn"), ["a"]);
}

#[test]
fn what_is_new_at_the_server_comes_too_and_none_twice() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    renew(&library);
    let new = ("c".to_string(), "Nebel".to_string());
    server.lock().unwrap().songs.push(new);

    // The new one fits exactly, the one of the list by its start.
    assert_eq!(ids(&library, "nebel"), ["c", "a"]);
}

#[test]
fn a_server_gone_leaves_the_own_hits_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    renew(&opened(dir.path(), &address, "ada"));
    server.lock().unwrap().down = true;

    let library = opened(dir.path(), &address, "ada");

    assert_eq!(ids(&library, "hafen"), ["b"]);
    assert!(library.search("nothing like it", 12).is_err());
}

#[test]
fn another_user_or_server_never_sees_these_names() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    renew(&opened(dir.path(), &address, "ada"));
    server.lock().unwrap().down = true;
    let (other, elsewhere) = serve(&SONGS);
    elsewhere.lock().unwrap().down = true;

    for library in [
        opened(dir.path(), &address, "bob"),
        opened(dir.path(), &other, "ada"),
    ] {
        assert!(library.names.find("hafen", 12).is_none());
    }
    // And the list of the first one is still there.
    let back = opened(dir.path(), &address, "ada");
    assert_eq!(ids(&back, "hafen"), ["b"]);
}

#[test]
fn a_damaged_or_oversized_file_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (address, _server) = serve(&SONGS);
    let file = dir.path().join("names-1.yaml");
    renew(&opened(dir.path(), &address, "ada"));
    let whole = std::fs::read_to_string(&file).unwrap();
    let huge = 257 * 1024 * 1024;

    for damage in [
        &|| std::fs::write(&file, &whole[..whole.len() / 2]).unwrap(),
        &|| std::fs::write(&file, whole.replace("Hafen\"", "Hafen\",\"track\":\"x\"")).unwrap(),
        &|| std::fs::File::create(&file).unwrap().set_len(huge).unwrap(),
    ] as [&dyn Fn(); 3]
    {
        damage();
        let library = opened(dir.path(), &address, "ada");
        assert!(library.names.find("hafen", 12).is_none());
        assert!(!file.exists());
    }
}

#[test]
fn every_page_is_fetched_and_a_server_without_offsets_ends() {
    let dir = tempfile::tempdir().unwrap();
    let many: Vec<(String, String)> = (0..1203)
        .map(|n| (format!("s{n}"), format!("Song {n}")))
        .collect();
    let (address, server) = serve(&[]);
    server.lock().unwrap().songs = many;
    let library = opened(dir.path(), &address, "ada");

    renew(&library);

    // 500, 500, 203 and the empty one.
    assert_eq!(listings(&server), 4);
    server.lock().unwrap().down = true;
    // Exact before the ones a typo away.
    assert_eq!(ids(&library, "1202")[0], "s1202");

    let mut fake = server.lock().unwrap();
    fake.down = false;
    fake.no_offsets = true;
    fake.songs.push(("new".into(), "Song new".into()));
    drop(fake);
    renew(&library);
    assert_eq!(listings(&server), 4 + 2);
}

#[test]
fn the_list_is_fetched_anew_after_new_songs_or_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    renew(&opened(dir.path(), &address, "ada"));
    let library = opened(dir.path(), &address, "ada");
    let first = listings(&server);

    server.lock().unwrap().scan = "tuesday".into();
    renew(&library);
    assert_eq!(listings(&server), first, "a scan without new music");

    server.lock().unwrap().scanning = true;
    renew(&library);
    assert_eq!(listings(&server), first, "a scan under way says no number");

    let mut fake = server.lock().unwrap();
    fake.scanning = false;
    fake.songs.push(("c".into(), "Nebel".into()));
    drop(fake);
    renew(&library);
    let second = listings(&server);
    assert!(second > first, "another number of songs");

    let file = dir.path().join("names-1.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut kept: Value = serde_json::from_str(&text).unwrap();
    kept["fetched-s"] = json!(1);
    std::fs::write(&file, kept.to_string()).unwrap();
    renew(&opened(dir.path(), &address, "ada"));
    assert!(listings(&server) > second, "a day old");
}

/// A list fetched while the server scanned may be half: fetched once more after it.
#[test]
fn a_list_of_a_running_scan_is_fetched_once_more() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    server.lock().unwrap().scanning = true;
    let library = opened(dir.path(), &address, "ada");
    renew(&library);
    let first = listings(&server);

    server.lock().unwrap().scanning = false;
    renew(&library);
    let second = listings(&server);
    renew(&library);

    assert!(second > first);
    assert_eq!(listings(&server), second);
}

#[test]
fn a_heart_given_since_lies_over_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    renew(&library);

    library.mark(Markable::Song, "b", Mark::Starred).unwrap();
    library.mark(Markable::Song, "b", Mark::Rated(4)).unwrap();
    server.lock().unwrap().down = true;

    let hits = library.search("hafen", 12).unwrap();
    assert!(hits.songs[0].starred);
    assert_eq!(hits.songs[0].rating, 4);
}

/// Heard while the list is old: a fetch that fails keeps it, one that works has it.
#[test]
fn a_heart_stays_until_a_newer_list_came() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    renew(&library);
    library.mark(Markable::Song, "b", Mark::Starred).unwrap();
    let hearted = |library: &Library| library.names.find("hafen", 12).unwrap().songs[0].starred;

    server.lock().unwrap().down = true;
    renew(&library);
    assert!(hearted(&library));

    server.lock().unwrap().down = false;
    let new = ("c".to_string(), "Nebel".to_string());
    server.lock().unwrap().songs.push(new);
    renew(&library);
    // The fake server keeps no hearts: the newer list counts.
    assert!(!hearted(&library));
}

#[test]
fn a_fetch_nobody_waits_for_is_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");

    library.names.renew(library.source().unwrap(), &|| false);

    assert_eq!(listings(&server), 0);
    assert!(library.names.find("hafen", 12).is_none());
}

/// Hearts given or taken in another program count after the next look, without the list
/// being fetched again.
#[test]
fn the_hearts_of_the_server_lie_over_the_list_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    renew(&opened(dir.path(), &address, "ada"));
    server.lock().unwrap().hearts = vec!["b".into()];
    let library = opened(dir.path(), &address, "ada");
    let hearted = |library: &Library| library.names.find("hafen", 12).unwrap().songs[0].starred;

    renew(&library);
    assert!(hearted(&library), "a heart given elsewhere");

    server.lock().unwrap().hearts.clear();
    renew(&library);
    assert!(!hearted(&library), "a heart taken elsewhere");
    assert_eq!(listings(&server), 2);
}

#[test]
fn a_page_that_fails_is_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    server.lock().unwrap().fail_pages = 2;
    let library = opened(dir.path(), &address, "ada");

    renew(&library);

    assert!(library.names.find("hafen", 12).is_some());
}

#[test]
fn the_thread_that_keeps_the_names_ends_with_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    let source = library.source.clone().unwrap();

    Names::keep(&library.names, source, Duration::ZERO);
    let until = Instant::now() + Duration::from_secs(10);
    while !dir.path().join("names-1.yaml").exists() {
        assert!(Instant::now() < until, "never written");
        std::thread::sleep(Duration::from_millis(10));
    }
    let names = Arc::downgrade(&library.names);
    drop(library);

    while names.strong_count() > 0 {
        assert!(Instant::now() < until, "the thread holds on");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(listings(&server) > 0);
}

/// The library goes while the list is on its way: no further page is asked, nothing written.
#[test]
fn a_fetch_under_way_stops_when_the_library_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&[]);
    let many = (0..3000).map(|n| (format!("s{n}"), format!("Song {n}")));
    let mut fake = server.lock().unwrap();
    fake.songs = many.collect();
    fake.page_delay = Duration::from_millis(100);
    drop(fake);
    let library = opened(dir.path(), &address, "ada");
    let source = library.source.clone().unwrap();

    Names::keep(&library.names, source, Duration::ZERO);
    let until = Instant::now() + Duration::from_secs(10);
    while listings(&server) == 0 {
        assert!(Instant::now() < until, "never asked");
        std::thread::sleep(Duration::from_millis(5));
    }
    let names = Arc::downgrade(&library.names);
    drop(library);
    while names.strong_count() > 0 {
        assert!(Instant::now() < until, "the thread holds on");
        std::thread::sleep(Duration::from_millis(10));
    }

    // Seven pages hold them all.
    assert!(listings(&server) < 3, "{} pages", listings(&server));
    assert!(!dir.path().join("names-1.yaml").exists());
}

/// A fetch that does not come is tried again soon, not in an hour.
#[test]
fn a_fetch_that_failed_is_tried_again_soon() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    server.lock().unwrap().fail_pages = usize::MAX;
    let library = opened(dir.path(), &address, "ada");

    let failed = library.names.renew(library.source().unwrap(), &|| true);
    // The first try and three more.
    assert_eq!(listings(&server), 4);
    server.lock().unwrap().fail_pages = 0;
    let done = library.names.renew(library.source().unwrap(), &|| true);

    assert_eq!((failed, done), (Renewed::Failed, Renewed::Done));
}

/// A heart given here while the server lists its hearts is newer than that list.
#[test]
fn a_heart_given_while_the_hearts_come_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    renew(&library);
    server.lock().unwrap().stars_delay = Duration::from_millis(300);
    let asked = |server: &Shared| server.lock().unwrap().stars_asked;
    let before = asked(&server);

    std::thread::scope(|scope| {
        scope.spawn(|| renew(&library));
        while asked(&server) == before {
            std::thread::sleep(Duration::from_millis(5));
        }
        library.names.marked(Markable::Song, "b", Mark::Starred);
    });

    let hits = library.names.find("hafen", 12).unwrap();
    assert!(hits.songs[0].starred);
}

/// A wrong password must not be tried again and again: the server may lock the account.
#[test]
fn a_refused_sign_in_is_tried_once_a_look() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    renew(&library);
    // Each call in turn is the first one refused.
    for (what, calls) in [("/rest/", 1), ("search3", 2), ("getStarred2", 3)] {
        let mut fake = server.lock().unwrap();
        fake.songs.push((what.to_string(), "Nebel".into()));
        fake.refuses = Some(what);
        fake.refused = 0;
        fake.calls.clear();
        drop(fake);

        renew(&library);

        let fake = server.lock().unwrap();
        assert_eq!(fake.refused, 1, "{what}: {:?}", fake.calls);
        if what != "getStarred2" {
            assert_eq!(fake.calls.len(), calls, "{what}: {:?}", fake.calls);
        }
    }
}

/// A heart given during a fetch does not make the stars heard before it new again.
#[test]
fn a_heart_during_a_fetch_leaves_older_stars_old() {
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = serve(&SONGS);
    let library = opened(dir.path(), &address, "ada");
    renew(&library);
    library.names.marked(Markable::Song, "b", Mark::Rated(3));
    let mut fake = server.lock().unwrap();
    fake.songs.push(("c".into(), "Nebel".into()));
    fake.page_delay = Duration::from_millis(200);
    fake.hearts = vec!["b".into()];
    drop(fake);
    let before = listings(&server);

    std::thread::scope(|scope| {
        scope.spawn(|| renew(&library));
        while listings(&server) == before {
            std::thread::sleep(Duration::from_millis(5));
        }
        library.names.marked(Markable::Song, "b", Mark::Starred);
    });

    let hits = library.names.find("hafen", 12).unwrap();
    // The newer list has no stars for it.
    assert_eq!((hits.songs[0].rating, hits.songs[0].starred), (0, true));
}
