use super::*;

fn song() -> Song {
    Song {
        id: "a-1/ü".into(),
        title: "Ebbe".into(),
        duration_s: 100,
        cover: Some("al-1".into()),
        ..Song::default()
    }
}

/// A voice or a song outside the queue, 90 s in.
fn heard() -> Status {
    Status {
        song: Some(song()),
        position_s: 90.0,
        length_s: Some(100.5),
        ..Status::default()
    }
}

#[test]
fn nothing_on_is_said_so() {
    let now = now(&Status::default(), 0.5, |_| String::new());
    assert_eq!((now.playing, &now.track), (Playing::No, &None));
    assert!(!now.can_play && !now.can_skip && !now.can_seek);
}

#[test]
fn the_song_heard_is_named_with_its_cover() {
    let now = now(&heard(), 0.5, |id| format!("file:///{id}"));
    let track = now.track.unwrap();
    assert_eq!(now.playing, Playing::Yes);
    assert_eq!((track.length_s, now.position_s), (100.5, 90.0));
    assert_eq!(track.cover, "file:///al-1");
    // Ids hold letters an object path does not take.
    assert_eq!(track.path, format!("{VOICE_PATH}612d312fc3bc"));
}

#[test]
fn a_leap_past_the_end_is_the_next_song() {
    let status = heard();
    let shown = shown(&status).unwrap();
    let by = |seconds| leap(&shown, &Wish::SeekBy(seconds));
    assert_eq!(by(-100.0), Some(Leap::To(0.0)));
    assert_eq!(by(5.0), Some(Leap::To(95.0)));
    assert_eq!(by(15.0), Some(Leap::Next));
}

#[test]
fn a_place_outside_the_song_or_in_another_is_ignored() {
    let status = heard();
    let shown = shown(&status).unwrap();
    let path = shown.path.clone();
    let to = |track: &str, at_s| {
        let track = track.to_string();
        leap(&shown, &Wish::SeekTo { track, at_s })
    };
    assert_eq!(to(&path, 12.0), Some(Leap::To(12.0)));
    assert_eq!(to(&path, -1.0), None);
    assert_eq!(to(&path, 101.0), None);
    assert_eq!(to("/other", 12.0), None);
}
