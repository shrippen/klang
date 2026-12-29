//! What goes out and what is taken of the answer.

use std::time::Duration;

use klang_http::testing::{ok, redirect, server};

use crate::{Client, Error};

const LIST: &str = r#"[
 {"stationuuid":"a","name":" Hafen\tFM ","url_resolved":"https://radio.invalid/a",
  "countrycode":"de","geo_lat":53.55,"geo_long":9.99,"codec":"MP3","bitrate":128,
  "clickcount":7,"hls":0,"tags":"pop,rock","state":"Hamburg","homepage":"https://a.invalid/"},
 {"stationuuid":"b","name":"No address"},
 "nonsense",
 {"stationuuid":"c","name":"Odd numbers","url":"http://radio.invalid/c",
  "geo_lat":"x","bitrate":-3,"clickcount":"many"}
]"#;

fn client(port: u16) -> Client {
    Client::at(&format!("http://127.0.0.1:{port}"))
}

#[test]
fn it_asks_for_the_working_stations_by_a_plain_name() {
    let (port, seen) = server(Duration::ZERO, vec![ok(LIST)]);
    client(port).fetch().unwrap();

    let request = seen.recv().unwrap();
    assert!(
        request
            .line
            .starts_with("GET /json/stations?hidebroken=true"),
        "{}",
        request.line
    );
    assert!(
        request.headers.contains("user-agent: klang/"),
        "{}",
        request.headers
    );
}

#[test]
fn broken_entries_are_left_out_and_odd_fields_are_empty() {
    let (port, _seen) = server(Duration::ZERO, vec![ok(LIST)]);
    let records = client(port).fetch().unwrap();

    let ids: Vec<_> = records.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["a", "c"]);
    assert_eq!(records[0].name, "Hafen FM");
    assert_eq!(records[0].country, "DE");
    assert_eq!(records[0].at, Some((53.55, 9.99)));
    assert_eq!(
        (records[1].at, records[1].bitrate, records[1].clicks),
        (None, 0, 0)
    );
}

#[test]
fn an_answer_that_is_no_list_is_refused() {
    for (answer, error) in [
        ("{}", Error::Malformed),
        ("[{\"name\":", Error::Malformed),
        ("[]", Error::Empty),
    ] {
        let (port, _seen) = server(Duration::ZERO, vec![ok(answer)]);
        assert_eq!(client(port).fetch(), Err(error), "{answer}");
    }
}

#[test]
fn an_error_status_is_told() {
    let answer = ("502 Bad Gateway".to_string(), "");
    let (port, _seen) = server(Duration::ZERO, vec![answer]);
    assert_eq!(client(port).fetch(), Err(Error::Status(502)));
}

#[test]
fn a_redirect_to_another_host_is_not_followed() {
    let (port, _seen) = server(
        Duration::ZERO,
        vec![redirect(302, "http://elsewhere.invalid/x")],
    );
    assert_eq!(client(port).fetch(), Err(Error::Status(302)));
}

#[test]
fn only_radio_browsers_own_servers_are_asked() {
    let list = r#"[{"name":"de1.api.radio-browser.info"},{"name":"evil.invalid"},
        {"name":"de1.api.radio-browser.info"},{"name":"x.api.radio-browser.info/../y"},{}]"#;
    assert_eq!(
        crate::client::servers(list.as_bytes()),
        ["de1.api.radio-browser.info"]
    );
}
