//! The internet radio stations the server keeps.

use super::*;

const RADIOS: &str = include_str!("../../tests/fixtures/internetradios.json");

#[test]
fn internet_radios_are_read() {
    let fake = Fake::default().json("getInternetRadioStations", RADIOS);

    let radios = fake.client().internet_radios().unwrap();

    assert_eq!(fake.endpoints(), ["getInternetRadioStations"]);
    assert_eq!(
        radios,
        [
            InternetRadio {
                id: "30DUPcaqcFeKqj4lm2Tlfd".into(),
                name: "Nordlicht Welle".into(),
                stream_url: "http://127.0.0.1:9/live.mp3".into(),
                home_page: Some("http://127.0.0.1:9/".into()),
                cover: Some("ra-30DUPcaqcFeKqj4lm2Tlfd".into()),
            },
            InternetRadio {
                id: "5mntTgVsVOmiGOEOl7HM7D".into(),
                name: "Ohne Seite".into(),
                stream_url: "http://127.0.0.1:9/b.ogg".into(),
                home_page: None,
                cover: None,
            },
        ]
    );
}

/// Without any station the server sends the empty object; one without an address is none.
#[test]
fn no_internet_radios_is_an_empty_list() {
    for found in [
        "{}",
        r#"{"internetRadioStation":[{"id":"1","name":"mute"}]}"#,
    ] {
        let body =
            format!(r#"{{"subsonic-response":{{"status":"ok","internetRadioStations":{found}}}}}"#);
        let fake = Fake::default().json("getInternetRadioStations", &body);

        assert_eq!(fake.client().internet_radios().unwrap(), []);
    }
}

/// A stream's address can carry a password: it never reaches a log.
#[test]
fn debug_leaves_the_address_out() {
    let radio = InternetRadio {
        id: "1".into(),
        name: "Harbour".into(),
        stream_url: "http://me:secret@127.0.0.1:9/live".into(),
        ..InternetRadio::default()
    };

    let shown = format!("{radio:?}");

    assert!(shown.contains("Harbour"), "{shown}");
    assert!(!shown.contains("secret"), "{shown}");
}
