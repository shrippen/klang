use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use klang_dsp::settings::{Band, FilterKind};
use klang_http::testing::{Answer, ok, server};

use crate::parse::parse;
use crate::{Client, Error, Headphone};

const FIXTURE: &str = include_str!("../fixtures/database_v1.jsonl");

const YES: fn() -> bool = || true;

fn read(text: &str) -> Vec<Headphone> {
    parse(text.as_bytes()).unwrap()
}

fn named(list: &[Headphone], model: &str) -> Headphone {
    list.iter().find(|one| one.model == model).unwrap().clone()
}

fn band(kind: FilterKind, hz: f32, gain_db: f32, q: f32) -> Band {
    Band {
        kind,
        hz,
        gain_db,
        q,
    }
}

#[test]
fn headphones_come_with_vendor_and_profiles() {
    let list = read(FIXTURE);
    let names: Vec<_> = list
        .iter()
        .map(|one| format!("{} {}", one.vendor, one.model))
        .collect();
    assert_eq!(
        names,
        [
            "Example Audio Buds",
            "Example Audio Studio 400",
            "Nordklang Fjord HD 70"
        ]
    );

    let studio = named(&list, "Studio 400");
    assert_eq!(studio.id, "example::studio");
    let authors: Vec<_> = studio.profiles.iter().map(|p| p.author.as_str()).collect();
    assert_eq!(authors, ["Anna Muster", "Ben Beispiel"]);

    let first = &studio.profiles[0];
    assert_eq!(first.details, "Measured by Lab A • Example Target");
    assert_eq!(first.preamp_db, -4.5);
    assert_eq!(
        first.bands,
        [
            band(FilterKind::LowShelf, 105.0, 4.0, 0.7),
            band(FilterKind::Peak, 2000.0, -3.0, 1.5),
            band(FilterKind::HighShelf, 10000.0, 1.5, 0.7),
        ]
    );
    assert_eq!((first.cut, first.unknown.len()), (0, 0));
}

#[test]
fn what_klang_cannot_take_is_left_out_and_said() {
    let list = read(FIXTURE);
    let many = &named(&list, "Buds").profiles[0];
    assert_eq!((many.bands.len(), many.cut), (10, 2));
    // The first of OPRA's order stay.
    assert_eq!(many.bands[9].hz, 1000.0);

    let odd = &named(&list, "Fjord HD 70").profiles[0];
    assert_eq!(odd.bands, [band(FilterKind::Peak, 1000.0, 2.0, 2.0)]);
    assert_eq!(
        odd.unknown,
        ["low_pass", "band_pass", "band_stop", "high_pass"]
    );
}

#[test]
fn a_list_without_a_headphone_is_empty_and_a_huge_line_is_passed_over() {
    assert_eq!(read(""), []);
    assert_eq!(read("<html>no</html>\n"), []);
    let long = format!("{}\n{FIXTURE}", "x".repeat(1_000_000));
    assert_eq!(read(&long).len(), 3);
}

fn local(replies: Vec<Answer>) -> (Client, std::sync::mpsc::Receiver<klang_http::testing::Seen>) {
    let (port, seen) = server(Duration::ZERO, replies);
    (
        Client::at(&format!("http://127.0.0.1:{port}/database_v1.jsonl")),
        seen,
    )
}

#[test]
fn nothing_goes_out_without_the_yes() {
    let (client, seen) = local(vec![ok("")]);
    assert_eq!(client.fetch(&|| false), Err(Error::NotAllowed));
    assert!(seen.try_recv().is_err());
}

#[test]
fn the_list_is_asked_for_once_and_tells_only_the_program() {
    let (client, seen) = local(vec![ok(FIXTURE)]);
    assert_eq!(client.fetch(&YES).unwrap().len(), 3);

    let request = seen.recv().unwrap();
    assert_eq!(request.line, "GET /database_v1.jsonl HTTP/1.1");
    let agent = format!("user-agent: klang/{}", env!("CARGO_PKG_VERSION"));
    assert!(request.headers.contains(&agent), "{}", request.headers);
    assert!(!request.headers.contains("cookie"));
}

#[test]
fn a_refusal_a_broken_or_a_too_large_answer_says_why() {
    let (client, _seen) = local(vec![("503 Busy".to_string(), "")]);
    assert_eq!(client.fetch(&YES), Err(Error::Status(503)));

    let (client, _seen) = local(vec![ok("<html></html>")]);
    assert_eq!(client.fetch(&YES), Err(Error::Empty));

    let (mut client, _seen) = local(vec![ok(FIXTURE)]);
    client.limits.bytes = 100;
    assert_eq!(client.fetch(&YES), Err(Error::TooLarge));
}

/// 200 000 newlines, packed to 229 bytes.
const PACKED_GZIP: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 237, 193, 33, 1, 0, 0, 0, 195, 32, 191, 254, 129, 159, 225,
    30, 40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 224, 53, 117, 213, 102, 112, 64, 13, 3, 0,
];

#[test]
fn the_limit_holds_for_what_is_unpacked() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let mut request = [0; 2048];
        let _ = stream.read(&mut request);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n",
            PACKED_GZIP.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(PACKED_GZIP);
    });

    let mut client = Client::at(&format!("http://127.0.0.1:{port}/"));
    client.limits.bytes = 100_000;
    assert_eq!(client.fetch(&YES), Err(Error::TooLarge));
}

#[test]
fn an_answer_that_stalls_halfway_took_too_long() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (done, held) = std::sync::mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let mut request = [0; 2048];
        let _ = stream.read(&mut request);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n{");
        let _ = held.recv();
    });

    let mut client = Client::at(&format!("http://127.0.0.1:{port}/"));
    client.limits.time = Duration::from_secs(2);
    assert_eq!(client.fetch(&YES), Err(Error::TimedOut));
    drop(done);
    server.join().unwrap();
}

#[test]
fn names_carry_no_control_characters_or_direction_marks() {
    let list = read(concat!(
        r#"{"type":"vendor","id":"v","data":{"name":"Ac\u200bme\t Audio"}}"#,
        "\n",
        r#"{"type":"product","id":"p","data":{"vendor_id":"v","name":"Stu\u202edio\n\u0007 400"}}"#,
        "\n",
        r#"{"type":"eq","id":"e","data":{"product_id":"p","author":"An\u2066na\r\nM","details":"\u200f",
            "parameters":{"bands":[{"type":"peak_dip","frequency":100,"gain_db":1,"q":1}]}}}"#
    ).replace("\n            ", " ").as_str());

    assert_eq!(list[0].vendor, "Acme Audio");
    assert_eq!(list[0].model, "Studio 400");
    assert_eq!(list[0].profiles[0].author, "Anna M");
    assert_eq!(list[0].profiles[0].details, "");
}
