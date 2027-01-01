//! A way through the library from one song, album or artist to another.
//!
//! ```text
//!  "Harbour Lights" (album)  ──▶ its most played song ─┐
//!                                                      ├─▶ from ─▶ … ─▶ to
//!  "Ines Valtonen" (artist)  ──▶ their most played ────┘
//! ```

use std::cmp::Reverse;

use klang_player::{Library, LibraryError, Song};
use klang_wire::{WayBy, WayEnd, What};

use super::loads::Kind;
use super::{Brought, Core};

/// Albums of an artist looked through for their most played song, the most played first.
const ARTIST_ALBUMS: usize = 24;
/// `troubles.js` words both.
const NO_SERVER_WAYS: &str = "Navidrome finds no ways any more: is its plugin still on?";
const PLUGIN_FAILED: &str = "Navidrome's plugin failed to find a way; the server's log says why";
/// How `klang-navidrome` words all Navidrome says of a plugin that fails.
const PLUGIN_ERROR: &str = "Navidrome reported an error (0): Internal Server Error";

pub(super) enum Way {
    /// The songs from one end to the other; none: there is no way.
    Songs(Vec<Song>),
    /// Both ends are one song.
    Same,
}

impl Core {
    /// Up to `count` songs from `from` to `to`, both among them.
    pub(crate) fn load_way(&mut self, from: WayEnd, to: WayEnd, count: usize, by: WayBy) -> i32 {
        self.spawn(Kind::Way, move |library| {
            way(&library, &from, &to, count, by).map(Brought::way)
        })
    }
}

fn way(
    library: &Library,
    from: &WayEnd,
    to: &WayEnd,
    count: usize,
    by: WayBy,
) -> Result<Way, String> {
    let from = stand_in(library, from)?;
    let to = stand_in(library, to)?;
    if from.id == to.id {
        return Ok(Way::Same);
    }

    let found = match by {
        WayBy::AudioMuse => library.path(&from.id, &to.id, count.saturating_sub(1)),
        WayBy::Navidrome => library.server_path(&from.id, &to.id, count),
    };
    let mut songs = match found {
        Err(LibraryError::SameSong) => return Ok(Way::Same),
        found => found.map_err(|why| said(by, why))?,
    };
    if songs.is_empty() {
        return Ok(Way::Songs(songs));
    }

    // The ends are the ones asked for, wherever and whether the source put them.
    songs.retain(|song| song.id != from.id && song.id != to.id);
    songs.truncate(count.saturating_sub(2));
    songs.insert(0, from);
    songs.push(to);

    Ok(Way::Songs(without_copies(songs)))
}

/// The reason as the window gets it. The ends are known by now, so "not found" is the way's
/// own: the server lost its plugin since the connect. Of a plugin that fails Navidrome only
/// says "Internal Server Error". What came is logged.
fn said(by: WayBy, why: LibraryError) -> String {
    if by == WayBy::Navidrome {
        log::warn!("Navidrome's way: {why}");
    }

    match (by, &why) {
        (WayBy::Navidrome, LibraryError::NotFound) => NO_SERVER_WAYS.into(),
        (WayBy::Navidrome, LibraryError::Navidrome(reported)) if reported == PLUGIN_ERROR => {
            PLUGIN_FAILED.into()
        }
        _ => why.to_string(),
    }
}

/// The way with no recording twice in a row.
fn without_copies(mut songs: Vec<Song>) -> Vec<Song> {
    // A copy (album, best-of) has its own id: told by title and artist.
    let copy = |a: &Song, b: &Song| a.title == b.title && a.artist == b.artist;
    let Some(end) = songs.pop() else {
        return songs;
    };

    songs.dedup_by(|next, before| copy(next, before));
    while songs.len() > 1 && songs.last().is_some_and(|last| copy(last, &end)) {
        songs.pop();
    }
    songs.push(end);

    songs
}

/// The song that stands for an end: itself, or the most played one of the album or artist.
fn stand_in(library: &Library, end: &WayEnd) -> Result<Song, String> {
    let fail = |why: LibraryError| why.to_string();
    let songs = match end.what {
        What::Song => return library.song(&end.id).map_err(fail),
        What::Album => library.album(&end.id).map_err(fail)?.1,
        What::Artist => artist_songs(library, &end.id).map_err(fail)?,
    };

    // The first of the most played: `min_by_key` keeps the earlier of two equals.
    let most = songs
        .into_iter()
        .min_by_key(|song| Reverse(song.play_count));
    most.ok_or_else(|| "nothing to start a way from".into())
}

fn artist_songs(library: &Library, id: &str) -> Result<Vec<Song>, LibraryError> {
    let mut albums = library.artist(id)?.1;
    albums.sort_by_key(|album| Reverse(album.play_count));

    let mut songs = Vec::new();
    for album in albums.iter().take(ARTIST_ALBUMS) {
        songs.extend(library.album(&album.id)?.1);
    }

    Ok(songs)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};

    use klang_player::Settings;

    use super::*;

    /// Navidrome and AudioMuse-AI in one, on this machine: `find_path` and `findSonicPath`
    /// get `status` and `body`, a `getSong` the song of its id, titled by the id up to its first '-'.
    fn servers(status: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());

        std::thread::spawn(move || {
            for mut socket in listener.incoming().flatten() {
                let (asked, form) = request(&socket);

                let path = asked.contains("/api/find_path") || asked.contains("/findSonicPath");
                let (status, body) = match path {
                    true => (status, body.to_string()),
                    false => ("200 OK", song_answer(&form)),
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });

        address
    }

    /// The request line and the body, a form for Navidrome.
    fn request(socket: &TcpStream) -> (String, String) {
        let mut from = BufReader::new(socket);
        let mut asked = String::new();
        from.read_line(&mut asked).unwrap();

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
        let mut body = vec![0; length];
        from.read_exact(&mut body).unwrap();

        (asked, String::from_utf8(body).unwrap())
    }

    /// Example: the form `…&id=from-copy` asks for the song "from".
    fn song_answer(form: &str) -> String {
        let mut parts = form.split('&');
        let id = parts.find_map(|part| part.strip_prefix("id="));
        let id = id.unwrap_or_default();
        let title = id.split('-').next();

        let song = serde_json::json!({ "id": id, "title": title, "artist": "Ada" });
        serde_json::json!({ "subsonic-response": { "status": "ok", "song": song } }).to_string()
    }

    /// The way from "from" to "to" against such servers.
    fn asked(status: &'static str, body: &'static str) -> Result<Way, String> {
        asked_by(WayBy::AudioMuse, status, body)
    }

    fn asked_by(by: WayBy, status: &'static str, body: &'static str) -> Result<Way, String> {
        let address = servers(status, body);
        let mut settings = Settings::default();
        settings.navidrome.url = address.clone();
        settings.audiomuse.url = address;
        let dir = tempfile::tempdir().unwrap();
        let history = dir.path().join("history.yaml");
        let library = Library::open(&settings, dir.path(), history).unwrap();

        let end = |id: &str| WayEnd {
            what: What::Song,
            id: id.into(),
        };
        way(&library, &end("from"), &end("to"), 10, by)
    }

    /// From AudioMuse-AI's refusal through player and service to `Way::Same`.
    #[test]
    fn two_copies_of_one_recording_as_ends_are_the_same_song() {
        let body = r#"{"error":"Start and end songs cannot be the same"}"#;
        let found = asked("400 Bad Request", body);

        assert!(matches!(found, Ok(Way::Same)), "{:?}", found.err());
    }

    #[test]
    fn a_way_the_server_found_has_no_copy_in_it() {
        let body = r#"{"path":[{"item_id":"from"},{"item_id":"from-copy"},{"item_id":"b"},{"item_id":"to"}]}"#;
        let Ok(Way::Songs(songs)) = asked("200 OK", body) else {
            panic!("no way");
        };
        let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();

        assert_eq!(ids, ["from", "b", "to"]);
    }

    /// The plugin may leave an end out or put it elsewhere.
    #[test]
    fn a_way_of_navidrome_begins_and_ends_on_the_ends_asked_for() {
        let body = r#"{"subsonic-response":{"status":"ok","sonicMatch":[
            {"entry":{"id":"to","title":"to"}},{"entry":{"id":"b","title":"b"}}]}}"#;
        let Ok(Way::Songs(songs)) = asked_by(WayBy::Navidrome, "200 OK", body) else {
            panic!("no way");
        };
        let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();

        assert_eq!(ids, ["from", "b", "to"]);
    }

    #[test]
    fn navidrome_without_a_way_gives_none_and_a_failing_server_says_so() {
        let none = r#"{"subsonic-response":{"status":"ok"}}"#;
        let found = asked_by(WayBy::Navidrome, "200 OK", none);
        assert!(matches!(found, Ok(Way::Songs(songs)) if songs.is_empty()));

        let failed = asked_by(WayBy::Navidrome, "500 Internal Server Error", "");
        assert!(failed.is_err());
    }

    /// A plugin turned off since the connect answers 404, a plugin that fails code 0. The
    /// window words these two (`troubles.js`).
    #[test]
    fn a_way_of_navidrome_that_fails_is_said_as_what_it_is() {
        let off = asked_by(WayBy::Navidrome, "404 Not Found", "404 page not found");
        assert_eq!(
            off.err().as_deref(),
            Some("Navidrome finds no ways any more: is its plugin still on?")
        );

        let broken = r#"{"subsonic-response":{"status":"failed",
            "error":{"code":0,"message":"Internal Server Error"}}}"#;
        let failed = asked_by(WayBy::Navidrome, "200 OK", broken);
        assert_eq!(
            failed.err().as_deref(),
            Some("Navidrome's plugin failed to find a way; the server's log says why")
        );
    }

    /// Only what a failing plugin looks like is said to be one.
    #[test]
    fn other_errors_of_navidrome_are_said_as_they_are() {
        let other = r#"{"subsonic-response":{"status":"failed",
            "error":{"code":10,"message":"Internal Server Error"}}}"#;
        let failed = asked_by(WayBy::Navidrome, "200 OK", other);
        assert_eq!(
            failed.err().as_deref(),
            Some("Navidrome: Navidrome reported an error (10): Internal Server Error")
        );

        let own = r#"{"subsonic-response":{"status":"failed",
            "error":{"code":0,"message":"library not allowed"}}}"#;
        let failed = asked_by(WayBy::Navidrome, "200 OK", own);
        assert_eq!(
            failed.err().as_deref(),
            Some("Navidrome: Navidrome reported an error (0): library not allowed")
        );
    }

    fn song(id: &str, title: &str) -> Song {
        Song {
            id: id.into(),
            title: title.into(),
            artist: "Ada".into(),
            ..Song::default()
        }
    }

    fn ids(songs: Vec<Song>) -> Vec<String> {
        without_copies(songs)
            .into_iter()
            .map(|song| song.id)
            .collect()
    }

    /// A recording kept twice (album, best-of) has two ids.
    #[test]
    fn a_copy_of_the_song_before_is_left_out_and_the_ends_stay() {
        let way = vec![
            song("from", "A"),
            song("from-copy", "A"),
            song("b", "B"),
            song("b-copy", "B"),
            song("to-copy", "C"),
            song("to", "C"),
        ];
        assert_eq!(ids(way), ["from", "b", "to"]);

        let ends = vec![song("from", "A"), song("to", "A")];
        assert_eq!(ids(ends), ["from", "to"]);
    }
}
