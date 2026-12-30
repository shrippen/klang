//! What goes out and what is taken of the answer.

use std::cell::Cell;
use std::time::{Duration, Instant};

use klang_http::Agent;
use klang_http::testing::{ok, redirect, server};

use crate::client::{Limits, first_answer};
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

const YES: fn() -> bool = || true;

fn client(port: u16) -> Client {
    Client::at(&format!("http://127.0.0.1:{port}"))
}

#[test]
fn it_asks_for_the_working_stations_by_a_plain_name() {
    let (port, seen) = server(Duration::ZERO, vec![ok(LIST)]);
    client(port).fetch(&YES).unwrap();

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
    let records = client(port).fetch(&YES).unwrap();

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
        assert_eq!(client(port).fetch(&YES), Err(error), "{answer}");
    }
}

#[test]
fn an_error_status_is_told() {
    let answer = ("502 Bad Gateway".to_string(), "");
    let (port, _seen) = server(Duration::ZERO, vec![answer]);
    assert_eq!(client(port).fetch(&YES), Err(Error::Status(502)));
}

#[test]
fn a_redirect_to_another_host_is_not_followed() {
    let (port, _seen) = server(
        Duration::ZERO,
        vec![redirect(302, "http://elsewhere.invalid/x")],
    );
    assert_eq!(client(port).fetch(&YES), Err(Error::Status(302)));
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

#[test]
fn coordinates_off_the_globe_are_none_and_the_list_reads_back() {
    let list = r#"[{"stationuuid":"a","name":"A","url":"https://radio.invalid/a",
        "geo_lat":1e39,"geo_long":9.0},
        {"stationuuid":"b","name":"B","url":"https://radio.invalid/b","geo_lat":100.5,"geo_long":9.0}]"#;
    let (port, _seen) = server(Duration::ZERO, vec![ok(list)]);
    let records = client(port).fetch(&YES).unwrap();

    assert!(records.iter().all(|r| r.at.is_none()));
    let kept = serde_json::to_string(&records).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<crate::Record>>(&kept).unwrap(),
        records
    );
}

#[test]
fn names_are_plain_text() {
    let list = "[{\"stationuuid\":\"a\",\"url\":\"https://radio.invalid/a\",
        \"name\":\"<b>Ra\u{202e}dio</b> <3 <img src=x>\"}]";
    let (port, _seen) = server(Duration::ZERO, vec![ok(list)]);
    assert_eq!(client(port).fetch(&YES).unwrap()[0].name, "Radio <3");
}

/// `count` stations as the server would send them.
fn many(count: usize) -> &'static str {
    let entries: Vec<String> = (0..count)
        .map(|i| format!(r#"{{"stationuuid":"{i}","name":"N","url":"https://radio.invalid/{i}"}}"#))
        .collect();

    format!("[{}]", entries.join(",")).leak()
}

fn limited(body: &'static str, change: impl FnOnce(&mut Limits)) -> Result<usize, Error> {
    let (port, _seen) = server(Duration::ZERO, vec![ok(body)]);
    let mut client = client(port);
    change(&mut client.limits);

    client.fetch(&YES).map(|records| records.len())
}

#[test]
fn a_list_longer_than_klang_takes_is_cut() {
    assert_eq!(limited(many(10), |l| l.stations = 3), Ok(3));
}

#[test]
fn more_bytes_than_klang_takes_are_refused() {
    assert_eq!(limited(many(10), |l| l.bytes = 100), Err(Error::TooLarge));
}

#[test]
fn a_list_that_takes_too_long_is_given_up() {
    assert_eq!(
        limited(many(10), |l| l.time = Duration::ZERO),
        Err(Error::TimedOut)
    );
}

#[test]
fn a_huge_entry_alone_is_left_out() {
    let list = format!(
        r#"[{{"stationuuid":"a","name":"A","url":"https://radio.invalid/a"}},
        {{"stationuuid":"b","name":"B","url":"https://radio.invalid/b","favicon":"{}"}},
        {{"stationuuid":"c","name":"C","url":"https://radio.invalid/c","x":[{}]}},
        {{"stationuuid":"d","name":"D","url":"https://radio.invalid/d"}}]"#,
        "x".repeat(100_000),
        "[],".repeat(100_000) + "[]"
    );
    assert_eq!(limited(list.leak(), |_| {}), Ok(2));
}

#[test]
fn a_list_far_larger_than_an_entry_may_be_comes_whole() {
    assert_eq!(limited(many(10), |l| l.entry_bytes = 200), Ok(10));
}

#[test]
fn the_time_is_for_all_servers_together() {
    let (slow, _first) = server(Duration::from_millis(600), vec![ok(many(1))]);
    let (quick, second) = server(Duration::ZERO, vec![ok(many(1))]);
    let bases = [slow, quick].map(|port| format!("http://127.0.0.1:{port}"));
    let limits = Limits {
        time: Duration::from_millis(200),
        ..Limits::default()
    };

    let until = Instant::now() + limits.time;
    let answer = first_answer(&Agent::new(), &bases, limits, until, &YES);
    assert_eq!(answer, Err(Error::TimedOut));
    assert!(second.try_recv().is_err());
}

/// Every connection asks again: after the no, no further server learns the address.
#[test]
fn after_the_no_the_next_server_is_not_asked() {
    let down = ("502 Bad Gateway".to_string(), "");
    let (first, asked) = server(Duration::ZERO, vec![down]);
    let (second, unasked) = server(Duration::ZERO, vec![ok(many(1))]);
    let bases = [first, second].map(|port| format!("http://127.0.0.1:{port}"));
    let limits = Limits::default();
    let questions = Cell::new(0);
    // Yes for the first server, no from then on.
    let once = || questions.replace(questions.get() + 1) == 0;

    let until = Instant::now() + limits.time;
    let answer = first_answer(&Agent::new(), &bases, limits, until, &once);
    assert_eq!(answer, Err(Error::NotAllowed));
    assert!(asked.try_recv().is_ok());
    assert!(unasked.try_recv().is_err());
}

#[test]
fn without_the_yes_the_client_connects_to_nobody() {
    let (port, seen) = server(Duration::ZERO, vec![ok(LIST)]);
    assert_eq!(client(port).fetch(&|| false), Err(Error::NotAllowed));
    assert!(seen.try_recv().is_err());
}

/// RUSTSEC-2026-0650: under a key of serde_json's own, text is read as JSON with the bound
/// on depth begun anew, so a short answer ran over the stack.
#[test]
fn a_deep_answer_is_an_error_not_a_crash() {
    let mut deep = "1".to_string();
    for _ in 0..13 {
        let text = serde_json::to_string(&deep).unwrap();
        let (open, close) = ("[".repeat(120), "]".repeat(120));
        deep = format!(r#"{open}{{"$serde_json::private::RawValue":{text}}}{close}"#);
    }
    assert!(deep.len() < 128 * 1024, "{}", deep.len());

    assert!(crate::client::servers(format!("[{deep}]").as_bytes()).is_empty());
}
