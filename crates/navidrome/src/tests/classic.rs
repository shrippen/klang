//! The works and movements of classical songs.

use super::*;
use crate::model::Movement;

/// The song with `extra` beside its id.
fn song_with(extra: &str) -> Song {
    let body = format!(r#"{{"subsonic-response":{{"status":"ok","song":{{"id":"s-1"{extra}}}}}}}"#);
    let fake = Fake::default().json("getSong", &body);
    fake.client().song("s-1").unwrap()
}

fn movement(name: &str, number: Option<u32>, count: Option<u32>) -> Movement {
    Movement {
        name: name.into(),
        number,
        count,
    }
}

#[test]
fn a_song_reads_its_work_and_movement() {
    let song = song_with(
        r#","works":[{"name":"Symphony No. 5","musicBrainzId":"d03b"}],
        "movements":[{"name":"Andante","number":2,"count":4}]"#,
    );

    assert_eq!(song.works, ["Symphony No. 5"]);
    assert_eq!(song.movements, [movement("Andante", Some(2), Some(4))]);
}

/// Tags are odd at times: what does not read is left out, the song stays.
#[test]
fn odd_works_and_movements_are_left_out() {
    let song = song_with(
        r#","works":[{"name":""},{"musicBrainzId":"x"},7,{"name":"Kept"}],
        "movements":[{"name":"Coda","number":"two","count":0},{"number":3},{},"x"]"#,
    );

    assert_eq!(song.id, "s-1");
    assert_eq!(song.works, ["Kept"]);
    assert_eq!(
        song.movements,
        [movement("Coda", None, None), movement("", Some(3), None)]
    );

    let none = song_with(r#","works":"no list","movements":null"#);
    assert!(none.works.is_empty());
    assert!(none.movements.is_empty());
}
