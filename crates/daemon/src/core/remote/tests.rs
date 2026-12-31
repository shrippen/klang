use klang_player::Tempo;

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
fn the_rate_on_the_bus_is_the_tempo_where_it_can_be_changed() {
    let rate = |tempo| {
        let status = Status { tempo, ..heard() };
        now(&status, 0.5, |_| String::new()).rate
    };
    assert_eq!(rate(None), None);
    assert_eq!(rate(Some(Tempo::of(125))), Some(1.25));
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

fn station(title: &str) -> Status {
    Status {
        on_air: Some(klang_player::OnAir {
            id: "r-1".into(),
            origin: Default::default(),
            name: "Harbour".into(),
            cover: Some("ra-1".into()),
            home_page: None,
            state: klang_player::AirState::Playing,
            title: title.into(),
            song: None,
            why: String::new(),
            tape: None,
        }),
        position_s: 12.0,
        ..Status::default()
    }
}

#[test]
fn a_station_is_named_by_its_title_and_cannot_be_sought_or_skipped() {
    let status = station("Vane - Salt Road");
    let now = now(&status, 0.5, |id| format!("file:///{id}"));
    assert_eq!(now.playing, Playing::Yes);
    assert!(now.can_play && !now.can_skip && !now.can_seek);
    assert!(running(&status), "play/pause pauses");
    let track = now.track.unwrap();
    assert_eq!(
        (track.title.as_str(), track.artist.as_str()),
        ("Vane - Salt Road", "Harbour")
    );
    assert_eq!(track.cover, "file:///ra-1");
    assert_eq!(track.length_s, 0.0);
}

#[test]
fn a_station_without_a_title_goes_by_its_name_and_a_paused_one_is_paused() {
    let mut status = station("");
    status.paused = true;
    let now = now(&status, 0.5, |_| String::new());
    assert_eq!(now.playing, Playing::Paused);
    assert!(!running(&status));
    assert_eq!(now.track.unwrap().title, "Harbour");
}

/// Ten minutes of the station held, two of them behind.
fn taped() -> Status {
    let mut status = station("Vane - Salt Road");
    let air = status.on_air.as_mut().unwrap();
    air.tape = Some(klang_player::Taped {
        from_s: 1000.0,
        held_s: 600.0,
        behind_s: 120.0,
        marks: Vec::new(),
    });
    status
}

#[test]
fn a_station_held_on_tape_is_sought_in_what_it_holds() {
    let status = taped();
    let told = now(&status, 0.5, |_| String::new());
    assert!(told.can_seek && !told.can_skip);
    // The second of the tape.
    assert_eq!(told.position_s, 1480.0);
    assert_eq!(told.track.unwrap().length_s, 0.0);

    let shown = shown(&status).unwrap();
    let by = |by_s| leap(&shown, &Wish::SeekBy(by_s));
    assert_eq!(by(-30.0), Some(Leap::To(450.0)));
    assert_eq!(by(-900.0), Some(Leap::To(0.0)));
    // Past the end is live, not another station.
    assert_eq!(by(900.0), Some(Leap::To(1380.0)));

    let track = shown.path.clone();
    let to = leap(
        &shown,
        &Wish::SeekTo {
            track,
            at_s: 1200.0,
        },
    );
    assert_eq!(to, Some(Leap::To(200.0)));
}
