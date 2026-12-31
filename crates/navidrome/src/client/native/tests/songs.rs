//! `songs_by_id` on the wire.

use super::*;

/// One song with all klang reads, as `/api/song` gives it.
const FULL: &str = r#"[{"id":"s1","title":"Aria","artist":"Ada","album":"Arias","albumId":"a1",
"duration":181.9,"suffix":"flac","bitRate":900,"sampleRate":44100,"bitDepth":16,"channels":2,
"trackNumber":3,"discNumber":1,"year":1999,"genre":"Opera","genres":[{"id":"g","name":"Opera"}],
"participants":{"artist":[{"id":"p1","name":"Ada"}],"albumartist":[{"id":"p2","name":"Bo"}],
"performer":[{"id":"p3","name":"Cy","subRole":"oboe"}]},
"tags":{"subtitle":["Live"],"albumversion":["(Deluxe)"],"work":["Suite"],
"movementname":["Allegro"],"movement":["2"],"movementtotal":["4"]},
"bpm":90,"playCount":5,"playDate":"2026-12-01T10:00:00Z","starred":true,"rating":4,
"rgTrackGain":-6.5,"hasCoverArt":true},{"id":"s2","title":"Bare","albumId":"a2"}]"#;

#[test]
fn songs_come_in_one_request_and_read_as_from_subsonic() {
    let (client, seen) = client(vec![ok(LOGIN), ok(FULL)]);

    let songs = client.songs_by_id(&["s1", "s2", "gone"]).unwrap();

    let sent = lines(&seen);
    assert_eq!(
        sent[1].line,
        "GET /api/song?id=s1&id=s2&id=gone&_start=0&_end=3 HTTP/1.1"
    );
    let full = &songs[0];
    assert_eq!(full.title, "Aria (Live)");
    assert_eq!(full.album, "Arias (Deluxe)");
    assert_eq!(full.duration_s, 181);
    assert_eq!(full.artists[0].name, "Ada");
    assert_eq!(full.album_artists[0].name, "Bo");
    assert_eq!(full.contributors[0].sub_role.as_deref(), Some("oboe"));
    assert_eq!(full.works, ["Suite"]);
    assert_eq!(full.movements[0].number, Some(2));
    assert_eq!(full.gain.and_then(|gain| gain.track_db), Some(-6.5));
    assert_eq!(full.cover.as_deref(), Some("mf-s1"));
    assert!(full.starred);
    assert_eq!((full.rating, full.play_count), (4, 5));
    assert_eq!(songs[1].cover.as_deref(), Some("al-a2"));
    assert_eq!(songs[1].played, None);
}

/// Lyrics and tags of a hundred songs are far more than other answers hold.
#[test]
fn an_answer_of_songs_may_be_large() {
    let lyrics = "la ".repeat(1_000_000);
    let body: &str = format!(r#"[{{"id":"s1","lyrics":"{lyrics}"}}]"#).leak();
    let (client, _seen) = client(vec![ok(LOGIN), ok(body)]);

    assert_eq!(client.songs_by_id(&["s1"]).unwrap().len(), 1);
}
