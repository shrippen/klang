//! The player's values as the JSON the QML pages read. Names are camelCase for QML.

use klang_player::connect::{Check, Checks, Problem};
use klang_player::history::{Heard, Missing};
use klang_player::{
    Album, Artist, ArtistInfo, Begun, Genre, Hits, Line, Lyrics, Made, Person, Playlist, Queue,
    Reason, Release, Rest, Song, Sound, Status, Undo, What, days_from_civil, today,
};
use klang_player::{Device, HaptikStatus};
use serde_json::{Value, json};

fn people(people: &[Person]) -> Vec<Value> {
    let named = |p: &Person| json!({"id": p.id, "name": p.name});
    people.iter().map(named).collect()
}

pub(crate) fn song(song: &Song) -> Value {
    let mut value = json!({
        "id": song.id,
        "title": song.title,
        "artist": song.artist,
        "album": song.album,
        "albumId": song.album_id,
        "year": song.year,
        "genre": song.genre,
        "genres": song.genres,
        "artists": people(&song.artists),
        "albumArtists": people(&song.album_artists),
        "contributors": song.contributors.iter().map(|c| json!({
            "role": c.role,
            "subRole": c.sub_role,
            "id": c.person.id,
            "name": c.person.name,
        })).collect::<Vec<_>>(),
        "duration": song.duration_s,
        "track": song.track,
        "disc": song.disc,
        "bpm": song.bpm,
        "plays": song.play_count,
        "starred": song.starred,
        "rating": song.rating,
        "cover": song.cover,
        "file": json!({
            "format": (!song.suffix.is_empty()).then_some(&song.suffix),
            "bitrate": song.bit_rate,
            "rate": song.sampling_rate,
            "depth": song.bit_depth,
            "channels": song.channels,
        }),
        "loudness": song.gain.map(|gain| json!({
            "trackGain": gain.track_db,
            "trackPeak": gain.track_peak,
            "albumGain": gain.album_db,
            "albumPeak": gain.album_peak,
        })),
    });
    add_classic(&mut value, song);
    value
}

/// Work and movement of a classical song; other songs, the most, have no such keys.
fn add_classic(value: &mut Value, song: &Song) {
    let movements = song.movements.iter();
    let movements =
        movements.map(|one| json!({"name": one.name, "number": one.number, "count": one.count}));
    add_said(
        value,
        [
            ("works", json!(song.works)),
            ("movements", movements.collect()),
        ],
    );
}

pub(crate) fn sound(sound: &Sound) -> Value {
    let mut value = song(&sound.song);
    value["energy"] = json!(sound.energy);
    value["valence"] = json!(sound.valence);
    value["bpm"] = json!(sound.bpm);
    value
}

pub(crate) fn album(album: &Album, songs: &[Song]) -> Value {
    let mut value = json!({
        "id": album.id,
        "name": album.name,
        "artist": album.artist,
        "artistId": album.artist_id,
        "year": album.year,
        "genre": album.genre,
        "duration": album.duration_s,
        "plays": album.play_count,
        "lastDays": album.played.as_deref().and_then(days_since),
        "starred": album.starred,
        "rating": album.rating,
        "cover": album.cover,
        "songs": songs.iter().map(song).collect::<Vec<_>>(),
    });
    add_release(&mut value, &album.release);
    value
}

/// The keys of what the release says; what it does not say has none.
fn add_release(value: &mut Value, of: &Release) {
    let discs = of.disc_titles.iter();
    let discs = discs.map(|one| json!({"disc": one.disc, "title": one.title}));
    let fields = [
        ("version", json!(of.version)),
        ("types", json!(of.types)),
        ("labels", json!(of.labels)),
        ("originalYear", json!(of.original_year)),
        ("releaseYear", json!(of.year)),
        ("discs", discs.collect()),
        ("genres", json!(of.genres)),
        ("moods", json!(of.moods)),
        ("compilation", json!(of.compilation)),
    ];
    add_said(value, fields);
}

/// Each field under its key, if it says something.
fn add_said<const N: usize>(value: &mut Value, fields: [(&str, Value); N]) {
    for (key, field) in fields.into_iter().filter(|(_, field)| says(field)) {
        value[key] = field;
    }
}

fn says(field: &Value) -> bool {
    match field {
        Value::Null => false,
        Value::Bool(set) => *set,
        Value::String(text) => !text.is_empty(),
        Value::Array(entries) => !entries.is_empty(),
        _ => true,
    }
}

/// {id, notes}: the notes on album `id` as plain text, "" if there are none.
pub(crate) fn album_notes(id: &str, notes: &str) -> Value {
    json!({"id": id, "notes": notes})
}

/// Albums as a list shows them: without their songs.
pub(crate) fn albums(albums: &[Album]) -> Value {
    albums.iter().map(|one| album(one, &[])).collect()
}

/// The genres by name: [{name, albums}], `albums` being how many albums the genre has.
pub(crate) fn genres(genres: &[Genre]) -> Value {
    genres
        .iter()
        .map(|one| json!({"name": one.name, "albums": one.album_count}))
        .collect()
}

/// {heard, added}, each as in `albums`.
pub(crate) fn lately(heard: &[Album], added: &[Album]) -> Value {
    json!({"heard": albums(heard), "added": albums(added)})
}

/// {id, lines: [{at, text, words, also}]}: the words of song `id`; `at` is null in a text
/// without times. `words` [{text, at, end}] joined are `text`, empty where only the line is
/// timed. `also` {translations: [{lang, text}], pronunciation or null}.
pub(crate) fn lyrics(id: &str, of: &Lyrics) -> Value {
    let lines: Vec<_> = of.lines.iter().map(lyrics_line).collect();
    json!({"id": id, "lines": lines})
}

fn lyrics_line(line: &Line) -> Value {
    let words = line.words.iter();
    let words = words.map(|w| json!({"text": w.text, "at": w.at_s, "end": w.end_s}));
    let translations = line.also.translations.iter();
    let translations = translations.map(|t| json!({"lang": t.lang, "text": t.text}));

    json!({
        "at": line.at_s,
        "text": line.text,
        "words": words.collect::<Vec<_>>(),
        "also": {
            "translations": translations.collect::<Vec<_>>(),
            "pronunciation": line.also.pronunciation,
        },
    })
}

/// {id, points: [0..1]}: the loudness of song `id` over its length.
pub(crate) fn wave(id: &str, points: &[f32]) -> Value {
    json!({"id": id, "points": points})
}

/// Albums as in `albums`, each with its `reason`.
pub(crate) fn picks(picks: &[(Reason, Album)]) -> Value {
    let one = |(reason, picked): &(Reason, Album)| {
        let mut value = album(picked, &[]);
        value["reason"] = json!(match reason {
            Reason::Often => "often",
            Reason::LongAgo => "longAgo",
            Reason::Barely => "barely",
        });
        value
    };
    picks.iter().map(one).collect()
}

/// {id, name, count, cover, starred, rating}; `count` is the number of albums.
fn artist(artist: &Artist) -> Value {
    json!({
        "id": artist.id,
        "name": artist.name,
        "count": artist.album_count,
        "cover": artist.cover,
        "starred": artist.starred,
        "rating": artist.rating,
    })
}

/// What an artist's page shows; the info and the top songs stay empty if the server has none.
#[derive(Default)]
pub(crate) struct ArtistPage {
    pub(crate) artist: Artist,
    pub(crate) albums: Vec<Album>,
    pub(crate) info: ArtistInfo,
    pub(crate) top: Vec<Song>,
}

impl ArtistPage {
    /// How much the page has to show: an artist only on others' albums still has songs.
    pub(crate) fn shown(&self) -> usize {
        let bio = usize::from(!self.info.biography.is_empty());
        self.albums.len() + self.top.len() + self.info.similar.len() + bio
    }
}

/// An artist with their `albums`, `bio` (plain text), `similar` ([{id, name, cover}]) and
/// `top` songs. The picture is `cover`.
pub(crate) fn artist_page(page: &ArtistPage) -> Value {
    let mut value = artist(&page.artist);
    let similar = page.info.similar.iter();
    value["albums"] = albums(&page.albums);
    value["bio"] = json!(page.info.biography);
    value["similar"] = similar
        .map(|one| json!({"id": one.id, "name": one.name, "cover": one.cover}))
        .collect();
    value["top"] = page.top.iter().map(song).collect();
    value
}

/// {id, name, comment, owner, count, duration, cover, readonly}; `count` is the number of songs.
fn playlist(list: &Playlist) -> Value {
    json!({
        "id": list.id,
        "name": list.name,
        "comment": list.comment,
        "owner": list.owner,
        "count": list.song_count,
        "duration": list.duration_s,
        "cover": list.cover,
        "readonly": list.readonly,
    })
}

pub(crate) fn playlists(lists: &[Playlist]) -> Value {
    lists.iter().map(playlist).collect()
}

/// A playlist with its `songs`.
pub(crate) fn playlist_page(of: &Playlist, songs_of: &[Song]) -> Value {
    let mut value = playlist(of);
    value["songs"] = songs_of.iter().map(song).collect();
    value
}

/// {songs, albums, artists}, each best first.
pub(crate) fn hits(found: &Hits) -> Value {
    json!({
        "songs": found.songs.iter().map(song).collect::<Vec<_>>(),
        "albums": albums(&found.albums),
        "artists": found.artists.iter().map(artist).collect::<Vec<_>>(),
    })
}

/// One row per album heard in a year: {year, albumId, hours, state, album, artist, songs,
/// trackIds, reason}. `state` is ok, gone (the server no longer has the album) or failed
/// (`reason` says why); `songs` are best first, `trackIds` in the album's order.
pub(crate) fn history(rows: &[Heard]) -> Value {
    let rows: Vec<Value> = rows.iter().map(heard).collect();
    Value::from(rows)
}

fn heard(row: &Heard) -> Value {
    let mut value = json!({
        "year": row.share.year,
        "albumId": row.share.album_id,
        "hours": row.share.hours,
        "state": "ok",
        "reason": "",
        "album": "",
        "artist": "",
        "songs": [],
        "trackIds": [],
    });
    match &row.album {
        Ok(found) => {
            value["album"] = json!(found.album.name);
            value["artist"] = json!(found.album.artist);
            value["songs"] = found.best.iter().map(song).collect();
            value["trackIds"] = found.tracks.iter().map(|song| json!(song.id)).collect();
        }
        Err(Missing::Gone) => value["state"] = json!("gone"),
        Err(Missing::Failed(why)) => {
            value["state"] = json!("failed");
            value["reason"] = json!(why);
        }
    }
    value
}

fn made(made: &Made) -> Value {
    match made {
        Made::Gapless => json!({"by": "gapless"}),
        Made::Crossfade { why } => json!({"by": "crossfade", "why": why}),
        Made::Server {
            style,
            tempo_from,
            tempo_to,
        } => json!({
            "by": "server",
            "style": style.name(),
            "tempoFrom": tempo_from,
            "tempoTo": tempo_to,
        }),
        Made::Here => json!({"by": "here"}),
    }
}

/// {kind: "off" | "after" | "song", left: seconds until the fade or null}.
fn sleep(rest: Rest) -> Value {
    match rest {
        Rest::Off => json!({"kind": "off", "left": null}),
        Rest::Left(left) => json!({"kind": "after", "left": left}),
        Rest::SongEnd => json!({"kind": "song", "left": null}),
    }
}

pub(crate) fn status(status: &Status) -> Value {
    json!({
        "song": status.song.as_ref().map(song),
        "next": status.next.as_ref().map(|(next, how)| json!({"song": song(next), "made": made(how)})),
        "position": status.position_s,
        "length": status.length_s,
        "paused": status.paused,
        "sleep": sleep(status.sleep),
        "repeat": status.queue.repeat().name(),
        "undo": undo(status.undo.as_deref()),
        "mixing": status.mixing,
        "layout": serde_json::to_value(status.layout).unwrap_or(Value::Null),
        "binaural": status.binaural,
        "haptik": status.haptik.as_ref().map(haptik),
        "voices": status.voices.iter().map(|(id, level, heard)| json!({"id": id, "level": level, "heard": heard})).collect::<Vec<_>>(),
    })
}

/// {playing: key or null, waits: seconds or null, entries: [{key, broken, next, song}]}, in
/// playing order.
pub(crate) fn queue(queue: &Queue) -> Value {
    let entries: Vec<Value> = queue
        .entries()
        .iter()
        .map(|entry| json!({"key": entry.key, "broken": entry.broken, "next": entry.next, "song": song(&entry.song)}))
        .collect();
    json!({"playing": queue.playing(), "waits": queue.waits(), "entries": entries})
}

/// What a queue is: its kind, the song it is named after, how many songs (`songs` only).
fn named(what: What<'_>) -> (&'static str, Option<&Song>, Option<usize>) {
    match what {
        What::Album(of) => ("album", Some(of), None),
        What::Radio(after) => ("radio", Some(after), None),
        What::Songs(count) => ("songs", None, Some(count)),
    }
}

/// {kind, count, named} of the queue an undo brings back, or null.
fn undo(undo: Option<&Undo>) -> Value {
    let Some(undo) = undo else {
        return Value::Null;
    };
    let (kind, named, count) = named(undo.what());
    json!({"kind": kind, "count": count, "named": named.map(song)})
}

/// The queues laid aside: [{id, kind, count, named, song, position}]. `named` is the song its
/// name comes from (one of the album, the radio's first), none for `songs`; `song` the one it
/// waits at.
pub(crate) fn begun(begun: &[Begun]) -> Value {
    let one = |begun: &Begun| {
        let (kind, named, count) = named(begun.what());
        json!({
            "id": begun.id,
            "kind": kind,
            "count": count,
            "named": named.map(song),
            "song": begun.song().map(song),
            "position": begun.position_s(),
        })
    };
    begun.iter().map(one).collect()
}

fn haptik(status: &HaptikStatus) -> Value {
    match status {
        HaptikStatus::Connecting => json!({"state": "connecting"}),
        HaptikStatus::Connected => json!({"state": "connected"}),
        HaptikStatus::Disconnected { why, retry_in } => {
            json!({"state": "disconnected", "why": why, "retryIn": retry_in.as_secs()})
        }
    }
}

/// The devices Intiface lists: [{index, name, now}].
pub(crate) fn devices(devices: &[Device]) -> Value {
    let devices: Vec<Value> = devices
        .iter()
        .map(|device| json!({"index": device.index, "name": device.name, "now": device.now}))
        .collect();
    Value::from(devices)
}

/// One server's answer: {state: ok|off|failed|checking, problem, detail}. The app puts
/// `problem` (missing, bad-address, unreachable, timed-out, rejected, answer) into words.
fn check(check: &Check) -> Value {
    let (problem, detail) = match check {
        Check::Ok => return json!({"state": "ok"}),
        Check::Off => return json!({"state": "off"}),
        Check::Failed(Problem::Missing) => ("missing", String::new()),
        Check::Failed(Problem::BadAddress) => ("bad-address", String::new()),
        Check::Failed(Problem::Unreachable) => ("unreachable", String::new()),
        Check::Failed(Problem::TimedOut) => ("timed-out", String::new()),
        Check::Failed(Problem::Rejected) => ("rejected", String::new()),
        Check::Failed(Problem::Answer(detail)) => ("answer", detail.clone()),
    };
    json!({"state": "failed", "problem": problem, "detail": detail})
}

/// {navidrome, audiomuse, player}: each server, and whether the player (sound device) opened.
pub(crate) fn checks(checks: &Checks, player: Option<&String>) -> Value {
    json!({
        "navidrome": check(&checks.navidrome),
        "audiomuse": check(&checks.audiomuse),
        "player": player.map_or(json!({"state": "ok"}), |why| json!({"state": "failed", "problem": "answer", "detail": why})),
    })
}

pub(crate) fn checking() -> Value {
    let asking = json!({"state": "checking"});
    json!({"navidrome": asking, "audiomuse": asking, "player": asking})
}

/// The demo has no servers to ask; only the player can fail.
pub(crate) fn demo_checks(player: Option<&String>) -> Value {
    checks(
        &Checks {
            navidrome: Check::Ok,
            audiomuse: Check::Ok,
        },
        player,
    )
}

/// Days from an ISO date (`2026-11-20` or `2026-11-20T…`) to today.
fn days_since(iso: &str) -> Option<i64> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    Some((today() - days_from_civil(year, month, day)).max(0))
}

#[cfg(test)]
mod tests {
    use klang_player::DiscTitle;
    use klang_player::history::{Found, YearShare};
    use klang_player::{Contributor, FadeStyle, Movement, ReplayGain};

    use super::*;

    #[test]
    fn lyrics_name_their_song_and_keep_the_times() {
        let line = |at_s, text: &str| klang_player::Line {
            at_s,
            text: text.into(),
            ..Default::default()
        };
        let mut first = line(Some(1.5), "One");
        first.words = vec![klang_player::Word {
            text: "One".into(),
            at_s: 1.5,
            end_s: None,
        }];
        first.also.translations = vec![klang_player::Translation {
            lang: "deu".into(),
            text: "Eins".into(),
        }];
        first.also.pronunciation = Some("wan".into());

        let words = Lyrics {
            lines: vec![first, line(None, "")],
        };
        assert_eq!(
            super::lyrics("a", &words),
            json!({"id": "a", "lines": [
                {"at": 1.5, "text": "One", "words": [{"text": "One", "at": 1.5, "end": null}],
                    "also": {"translations": [{"lang": "deu", "text": "Eins"}], "pronunciation": "wan"}},
                {"at": null, "text": "", "words": [],
                    "also": {"translations": [], "pronunciation": null}},
            ]})
        );
    }

    #[test]
    fn a_wave_names_its_song() {
        assert_eq!(
            super::wave("a", &[0.5, 1.0]),
            json!({"id": "a", "points": [0.5, 1.0]})
        );
    }

    #[test]
    fn a_server_mix_reports_its_style_and_tempos() {
        let how = Made::Server {
            style: FadeStyle::EqBlend,
            tempo_from: Some(124.3),
            tempo_to: None,
        };
        assert_eq!(
            super::made(&how),
            json!({"by": "server", "style": "eq_blend", "tempoFrom": 124.3, "tempoTo": null})
        );
    }

    fn heard(album: &str, found: Result<Found, Missing>) -> Heard {
        let share = YearShare {
            year: 2025,
            album_id: album.into(),
            hours: 2.5,
        };
        Heard {
            share,
            album: found,
        }
    }

    fn track(id: &str, plays: u32) -> Song {
        Song {
            id: id.into(),
            play_count: plays,
            ..Song::default()
        }
    }

    /// The names come from the album, the songs best first, the track ids in album order.
    #[test]
    fn a_history_row_carries_name_songs_and_tracks() {
        let found = Found {
            album: Album {
                name: "Night".into(),
                artist: "Ann".into(),
                ..Album::default()
            },
            best: vec![track("b", 3), track("a", 0)],
            tracks: vec![track("a", 0), track("b", 3)],
        };
        let row = &super::history(&[heard("x", Ok(found))])[0];

        assert_eq!(row["state"], "ok");
        assert_eq!(row["album"], "Night");
        assert_eq!(row["artist"], "Ann");
        assert_eq!(row["hours"], 2.5);
        assert_eq!(row["songs"][0]["id"], "b");
        assert_eq!(row["trackIds"], json!(["a", "b"]));
    }

    /// A missing album says gone or failed with the reason, not just an empty name.
    #[test]
    fn a_missing_album_says_why() {
        let rows = super::history(&[
            heard("x", Err(Missing::Gone)),
            heard("y", Err(Missing::Failed("timed out".into()))),
        ]);

        assert_eq!(rows[0]["state"], "gone");
        assert_eq!(rows[1]["state"], "failed");
        assert_eq!(rows[1]["reason"], "timed out");
        assert_eq!(rows[1]["songs"], json!([]));
    }

    /// A page links each person by id and shows the instrument after the name.
    #[test]
    fn songs_carry_people_and_genres() {
        let who = |id: &str, name: &str| Person {
            id: id.into(),
            name: name.into(),
        };
        let song = Song {
            genres: vec!["Pop".into()],
            artists: vec![who("a1", "Ann")],
            album_artists: vec![who("a2", "Bo")],
            contributors: vec![Contributor {
                role: "performer".into(),
                sub_role: Some("synth".into()),
                person: who("a3", "Cy"),
            }],
            ..Song::default()
        };
        let value = super::song(&song);

        assert_eq!(value["genres"], json!(["Pop"]));
        assert_eq!(value["artists"], json!([{"id": "a1", "name": "Ann"}]));
        assert_eq!(value["albumArtists"][0]["name"], "Bo");
        assert_eq!(
            value["contributors"][0],
            json!({"role": "performer", "subRole": "synth", "id": "a3", "name": "Cy"})
        );
    }

    #[test]
    fn a_song_carries_work_and_movement_only_if_it_has_them() {
        let bare = super::song(&Song::default());
        assert!(bare.get("works").is_none() && bare.get("movements").is_none());

        let song = Song {
            works: vec!["Fifth".into()],
            movements: vec![Movement {
                name: "Andante".into(),
                number: Some(2),
                count: None,
            }],
            ..Song::default()
        };
        let value = super::song(&song);

        assert_eq!(value["works"], json!(["Fifth"]));
        assert_eq!(
            value["movements"],
            json!([{"name": "Andante", "number": 2, "count": null}])
        );
    }

    #[test]
    fn the_status_says_whether_points_can_be_heard_binaurally() {
        let status = Status {
            binaural: true,
            ..Status::default()
        };
        assert_eq!(super::status(&status)["binaural"], true);
    }

    /// The artist page carries what the info and the top songs add.
    #[test]
    fn an_artist_page_carries_bio_similar_and_top_songs() {
        let page = ArtistPage {
            info: ArtistInfo {
                biography: "Bio".into(),
                similar: vec![Artist {
                    id: "a2".into(),
                    name: "Bo".into(),
                    ..Artist::default()
                }],
            },
            top: vec![Song {
                id: "s1".into(),
                ..Song::default()
            }],
            ..ArtistPage::default()
        };
        let value = super::artist_page(&page);

        assert_eq!(value["bio"], "Bio");
        assert_eq!(value["similar"][0]["name"], "Bo");
        assert_eq!(value["similar"][0]["cover"], Value::Null);
        assert_eq!(value["top"][0]["id"], "s1");
        assert_eq!(value["albums"], json!([]));
    }

    #[test]
    fn a_song_carries_its_file_and_loudness() {
        let bare = super::song(&Song::default());
        assert_eq!(bare["file"]["format"], Value::Null);
        assert_eq!(bare["file"]["rate"], Value::Null);
        assert_eq!(bare["loudness"], Value::Null);

        let full = Song {
            suffix: "flac".into(),
            bit_rate: Some(900),
            sampling_rate: Some(44100),
            bit_depth: Some(16),
            channels: Some(2),
            gain: Some(ReplayGain {
                track_db: Some(-7.3),
                track_peak: Some(0.98),
                ..ReplayGain::default()
            }),
            ..Song::default()
        };
        let value = super::song(&full);
        assert_eq!(value["file"]["format"], "flac");
        assert_eq!(value["file"]["bitrate"], 900);
        assert_eq!(value["file"]["rate"], 44100);
        assert_eq!(value["file"]["depth"], 16);
        assert_eq!(value["file"]["channels"], 2);
        assert_eq!(
            value["loudness"]["trackPeak"]
                .as_f64()
                .map(|p| (p * 100.0).round()),
            Some(98.0)
        );
        assert_eq!(value["loudness"]["albumGain"], Value::Null);
    }

    /// A page asks `app.cover` with this id; none stays null, not an empty string.
    #[test]
    fn songs_and_albums_carry_their_cover_id() {
        let with = Song {
            cover: Some("al-1".into()),
            ..Song::default()
        };
        assert_eq!(super::song(&with)["cover"], "al-1");
        assert_eq!(super::song(&Song::default())["cover"], Value::Null);

        let album = Album {
            cover: Some("al-1".into()),
            ..Album::default()
        };
        assert_eq!(super::album(&album, &[])["cover"], "al-1");
    }

    #[test]
    fn an_album_carries_what_its_release_says() {
        let album = Album {
            release: Release {
                version: "Deluxe Edition".into(),
                types: vec!["EP".into()],
                labels: vec!["Tidewater".into()],
                original_year: Some(1998),
                year: Some(2016),
                disc_titles: vec![DiscTitle {
                    disc: 2,
                    title: "Live".into(),
                }],
                genres: vec!["Ambient".into()],
                moods: vec!["calm".into()],
                compilation: true,
            },
            ..Album::default()
        };
        let value = super::album(&album, &[]);

        assert_eq!(value["version"], "Deluxe Edition");
        assert_eq!(value["types"], json!(["EP"]));
        assert_eq!(value["labels"], json!(["Tidewater"]));
        assert_eq!(
            (&value["originalYear"], &value["releaseYear"]),
            (&json!(1998), &json!(2016))
        );
        assert_eq!(value["discs"], json!([{"disc": 2, "title": "Live"}]));
        assert_eq!(value["genres"], json!(["Ambient"]));
        assert_eq!(value["moods"], json!(["calm"]));
        assert_eq!(value["compilation"], true);
    }

    /// What the server does not say has no key at all.
    #[test]
    fn a_plain_album_carries_no_release_keys() {
        let value = super::album(&Album::default(), &[]);
        let keys = [
            "version",
            "types",
            "labels",
            "originalYear",
            "releaseYear",
            "discs",
            "genres",
            "moods",
            "compilation",
        ];

        assert!(keys.iter().all(|key| value.get(key).is_none()), "{value}");
    }

    #[test]
    fn album_notes_name_their_album() {
        let value = super::album_notes("al-1", "Words");
        assert_eq!(value, json!({"id": "al-1", "notes": "Words"}));
    }
}
