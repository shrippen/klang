use std::io::ErrorKind;

use ureq::unversioned::transport::{Buffers, ConnectionDetails, LazyBuffers, Transport};

use super::testing::{Answer, ok, redirect, server};
use super::*;

const NO_WAIT: Duration = Duration::ZERO;
/// Room for the request of a fake connection.
const BUFFER: usize = 4096;

fn form() -> Vec<(String, String)> {
    vec![("t".to_string(), "token&salt".to_string())]
}

/// The status of a POST with the form to a server on `port`.
fn post(port: u16, timeout: Option<Duration>) -> Result<u16, Failure> {
    let call = Call {
        url: &format!("http://127.0.0.1:{port}/rest/ping"),
        query: &[],
        body: Body::Form(&form()),
        bearer: "",
        header: None,
        timeout,
    };

    Agent::new()
        .send(&call)
        .map(|reply| reply.status().as_u16())
}

fn answers(replies: Vec<Answer>) -> (u16, std::sync::mpsc::Receiver<testing::Seen>) {
    server(NO_WAIT, replies)
}

#[test]
fn an_address_needs_http_and_loses_its_last_slash() {
    assert_eq!(
        base(" https://navi.lan/x/ "),
        Ok("https://navi.lan/x".into())
    );
    for address in ["", "navi.lan", "ftp://navi.lan"] {
        assert_eq!(base(address), Err(Failure::BadUrl), "{address}");
    }
}

#[test]
fn a_redirect_is_answered_with_the_same_body() {
    for status in REDIRECTS {
        let (port, seen) = answers(vec![redirect(status, "/moved/rest/ping"), ok("{}")]);
        assert_eq!(post(port, None), Ok(200));

        let first = seen.recv().unwrap();
        let second = seen.recv().unwrap();
        assert_eq!(second.line, "POST /moved/rest/ping HTTP/1.1", "{status}");
        assert_eq!(second.body, first.body, "{status}");
        assert!(!second.headers.contains("authorization"), "{status}");
    }
}

/// Neither words nor token leave for a host the person did not name.
#[test]
fn a_redirect_to_another_host_is_the_answer_and_gets_nothing() {
    for body in [Body::None, Body::Form(&form()), Body::Json("{}")] {
        let (other, unseen) = answers(vec![ok("{}")]);
        // `localhost` is another host name than the one asked.
        let elsewhere = format!("http://localhost:{other}/rest/ping");
        let (port, _seen) = answers(vec![redirect(301, &elsewhere)]);
        let call = Call {
            url: &format!("http://127.0.0.1:{port}/rest/ping"),
            query: &[],
            body,
            bearer: "s3cret",
            header: None,
            timeout: None,
        };

        let answer = Agent::new()
            .send(&call)
            .map(|reply| reply.status().as_u16());

        assert_eq!(answer, Ok(301));
        assert!(unseen.try_recv().is_err());
    }
}

/// Two waits, each below the limit, together above it.
#[test]
fn the_limit_holds_over_redirects() {
    const LIMIT: Duration = Duration::from_millis(1000);
    const WAIT: Duration = Duration::from_millis(700);
    let (port, _seen) = server(WAIT, vec![redirect(302, "/rest/ping"), ok("{}")]);

    assert_eq!(post(port, Some(LIMIT)), Err(Failure::TimedOut));
}

#[test]
fn redirects_end() {
    let again = || redirect(302, "/rest/ping");
    let (port, _seen) = answers(vec![again(), again(), again(), again()]);

    assert_eq!(post(port, None), Ok(302));
}

#[test]
fn a_redirect_without_a_host_stays_on_the_server() {
    let to = |location| redirect_target("https://navi.lan/music/rest/ping?x=/1", location);

    let beside = to("pong");
    assert_eq!(beside.as_deref(), Some("https://navi.lan/music/rest/pong"));
    let root = to("/rest/ping");
    assert_eq!(root.as_deref(), Some("https://navi.lan/rest/ping"));
    let same = to("//navi.lan/rest/ping");
    assert_eq!(same.as_deref(), Some("https://navi.lan/rest/ping"));
    assert_eq!(to("//other.lan/rest/ping"), None);
}

#[test]
fn a_redirect_may_go_to_https_but_not_back() {
    let to_https = redirect_target("http://navi.lan/rest/ping", "https://Navi.lan/rest/ping");
    let to_http = redirect_target("https://navi.lan/rest/ping", "http://navi.lan/rest/ping");

    assert_eq!(to_https.as_deref(), Some("https://Navi.lan/rest/ping"));
    assert_eq!(to_http, None);
}

#[test]
fn a_server_that_is_not_there_is_unreachable() {
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = gone.local_addr().unwrap().port();
    drop(gone);

    assert_eq!(post(port, None), Err(Failure::Unreachable));
}

/// Another port is another service; only the way from http to https needs one.
#[test]
fn a_redirect_stays_on_the_port() {
    let to = |from, location| redirect_target(from, location).is_some();

    assert!(!to("http://nas:8000/api", "http://nas:9000/api"));
    assert!(!to("https://nas/api", "https://nas:8443/api"));
    assert!(to("http://nas/api", "http://nas:80/api"));
    assert!(to("http://nas:8000/api", "https://nas:8443/api"));
    assert!(to("http://nas:8000/api", "https://nas/api"));
}

#[test]
fn dots_in_a_redirect_are_resolved() {
    let to = |location| redirect_target("http://nas/api/similar", location).unwrap();

    assert_eq!(
        to("../muse/api/similar?n=../3"),
        "http://nas/muse/api/similar?n=../3"
    );
    assert_eq!(to("./near"), "http://nas/api/near");
    assert_eq!(to("/a/b/../../../c/"), "http://nas/c/");
    assert_eq!(to("http://nas/x/../y"), "http://nas/y");
    assert_eq!(to("?n=3"), "http://nas/api/similar?n=3");
}

/// A server with its own sign-in asks for its own header, and replaces with PUT.
#[test]
fn a_put_carries_its_header_and_body() {
    let (port, seen) = answers(vec![ok("{}")]);
    let call = Call {
        url: &format!("http://127.0.0.1:{port}/api/playlist/1"),
        query: &[],
        body: Body::Put(r#"{"name":"x"}"#),
        bearer: "",
        header: Some(("x-own-authorization", "Bearer t0k")),
        timeout: None,
    };

    Agent::new().send(&call).unwrap();

    let sent = seen.recv().unwrap();
    assert_eq!(sent.line, "PUT /api/playlist/1 HTTP/1.1");
    assert!(sent.headers.contains("x-own-authorization: bearer t0k"));
    assert_eq!(sent.body, r#"{"name":"x"}"#);
}

const WAIT: Duration = Duration::from_secs(2);

/// Another server on this machine: another port, so another door.
fn elsewhere(status: u16) -> (String, std::sync::mpsc::Receiver<testing::Seen>) {
    let (port, seen) = server(Duration::ZERO, vec![ok("audio")]);
    (format!("http://127.0.0.1:{port}/live?key={status}"), seen)
}

#[test]
fn a_public_stream_follows_to_another_host() {
    let (target, seen) = elsewhere(302);
    let (port, first) = server(Duration::ZERO, vec![redirect(302, &target)]);
    let url = format!("http://user:secret@127.0.0.1:{port}/radio");

    let (reply, end) = Agent::new().stream(&url, Ask::Titles).unwrap();

    assert_eq!(reply.status(), 200);
    assert_eq!(end, target);
    let first = first.recv_timeout(WAIT).unwrap();
    assert!(
        first.headers.contains("icy-metadata: 1"),
        "{}",
        first.headers
    );
    assert!(
        first.headers.contains("authorization: basic"),
        "the typed login"
    );
    let second = seen.recv_timeout(WAIT).unwrap();
    assert!(
        second.headers.contains("icy-metadata: 1"),
        "{}",
        second.headers
    );
    assert!(
        !second.headers.contains("authorization"),
        "{}",
        second.headers
    );
}

#[test]
fn a_login_in_the_address_is_not_taken_elsewhere() {
    let (port, seen) = server(Duration::ZERO, vec![ok("audio")]);
    let target = format!("http://user:secret@127.0.0.1:{port}/live");
    let (port, _first) = server(Duration::ZERO, vec![redirect(302, &target)]);

    let url = format!("http://127.0.0.1:{port}/radio");
    let (_, end) = Agent::new().stream(&url, Ask::Plain).unwrap();

    assert!(!end.contains("secret"), "{end}");
    let seen = seen.recv_timeout(WAIT).unwrap();
    assert!(!seen.headers.contains("authorization"), "{}", seen.headers);
    assert!(!seen.headers.contains("icy-metadata"), "{}", seen.headers);
}

/// Stations often leave https for a plain http server; nothing secret goes along.
#[test]
fn a_public_stream_may_leave_https() {
    let to = |from, location| public_target(from, location);

    assert_eq!(
        to("https://u:p@radio.lan/a", "http://cdn.lan/b").as_deref(),
        Some("http://cdn.lan/b")
    );
    assert_eq!(
        to("https://u:p@radio.lan/a", "http://u:p@radio.lan/b").as_deref(),
        Some("http://radio.lan/b")
    );
    assert_eq!(to("https://radio.lan/a", "ftp://cdn.lan/b"), None);
    assert_eq!(to("https://radio.lan/a", "file:///etc/passwd"), None);
}

/// Old Shoutcast servers answer `ICY 200 OK`, which is no HTTP: klang cannot play them.
#[test]
fn an_old_shoutcast_answer_is_no_answer() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let mut request = [0; 1024];
        let _ = std::io::Read::read(&mut stream, &mut request);
        let _ = std::io::Write::write_all(&mut stream, b"ICY 200 OK\r\nicy-name: a\r\n\r\nabc");
    });

    let url = format!("http://127.0.0.1:{port}/");
    let reply = Agent::new().stream(&url, Ask::Titles);

    assert_eq!(reply.err(), Some(Failure::Unreachable));
}

#[test]
fn a_download_is_never_sent_on_to_http() {
    let https = "https://a.example/x";
    assert_eq!(secure_target(https, "http://a.example/x"), None);
    assert_eq!(secure_target(https, "HTTP://b.example/y"), None);
    assert_eq!(
        secure_target("http://a.example/x", "http://b.example/y"),
        None
    );
    let on = |to| secure_target(https, to);
    assert_eq!(
        on("https://b.example/y").as_deref(),
        Some("https://b.example/y")
    );
    assert_eq!(on("/y").as_deref(), Some("https://a.example/y"));
}

#[test]
fn a_download_does_not_follow_a_redirect_to_http() {
    let (other, elsewhere) = server(Duration::ZERO, vec![ok("x")]);
    let away = format!("http://127.0.0.1:{other}/y");
    let (port, _asked) = server(Duration::ZERO, vec![redirect(302, &away)]);

    let url = format!("http://127.0.0.1:{port}/x");
    let (reply, end) = Agent::new().download(&url).unwrap();

    assert_eq!(reply.status().as_u16(), 302);
    assert_eq!(end, url);
    assert!(elsewhere.try_recv().is_err());
}

/// What a POST to `url` that brought no answer says of where it got.
fn lost(url: &str, timeout: Option<Duration>) -> (Failure, Arrival) {
    let call = Call {
        url,
        query: &[],
        body: Body::Form(&form()),
        bearer: "",
        header: None,
        timeout,
    };

    Agent::new().deliver(&call).map(drop).unwrap_err()
}

#[test]
fn a_refused_connection_or_an_unknown_name_never_arrived() {
    let never = (Failure::Unreachable, Arrival::Never);
    // Nothing listens on port 1; `.invalid` names nothing (RFC 2606).
    assert_eq!(lost("http://127.0.0.1:1/x", None), never);
    assert_eq!(lost("http://klang.invalid/x", None), never);
    assert_eq!(lost("http://klang.invalid/x", Some(IDLE_TIMEOUT)), never);
    assert_eq!(
        lost("http://127.0.0.1:1/x", Some(NO_WAIT)),
        (Failure::TimedOut, Arrival::Never)
    );
}

/// The server read the request, or may have.
#[test]
fn a_request_without_its_answer_may_have_arrived() {
    let (port, _seen) = server(IDLE_TIMEOUT, vec![ok("{}")]);
    let url = format!("http://127.0.0.1:{port}/x");
    let late = lost(&url, Some(Duration::from_millis(200)));
    assert_eq!(late, (Failure::TimedOut, Arrival::Maybe));

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/x", listener.local_addr().unwrap());
    // Hangs up without a word.
    std::thread::spawn(move || drop(listener.accept()));
    assert_eq!(lost(&url, None), (Failure::Unreachable, Arrival::Maybe));
}

/// The first request reached a server, whatever becomes of the one it was sent on to.
#[test]
fn after_a_redirect_nothing_counts_as_never_arrived() {
    let (port, _seen) = answers(vec![redirect(307, "https://127.0.0.1:1/x")]);
    let url = format!("http://127.0.0.1:{port}/x");

    assert_eq!(lost(&url, None), (Failure::Unreachable, Arrival::Maybe));
}

/// Stands for the network: fails while connecting, or once the connection stands.
#[derive(Debug, Clone, Copy)]
enum Fails {
    Connecting(Cause),
    Standing(Cause),
}

#[derive(Debug, Clone, Copy)]
enum Cause {
    Io(ErrorKind),
    Late,
}

impl From<Cause> for ureq::Error {
    fn from(cause: Cause) -> ureq::Error {
        match cause {
            Cause::Io(kind) => ureq::Error::Io(kind.into()),
            Cause::Late => ureq::Error::Timeout(ureq::Timeout::Global),
        }
    }
}

#[derive(Debug)]
struct Broken {
    cause: Cause,
    buffers: LazyBuffers,
}

impl Connector for Fails {
    type Out = Broken;

    fn connect(&self, _: &ConnectionDetails, _: Option<()>) -> Result<Option<Broken>, ureq::Error> {
        match *self {
            Fails::Connecting(cause) => Err(cause.into()),
            Fails::Standing(cause) => Ok(Some(Broken {
                cause,
                buffers: LazyBuffers::new(BUFFER, BUFFER),
            })),
        }
    }
}

impl Transport for Broken {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, _: usize, _: NextTimeout) -> Result<(), ureq::Error> {
        Err(self.cause.into())
    }

    fn await_input(&mut self, _: NextTimeout) -> Result<bool, ureq::Error> {
        Err(self.cause.into())
    }

    fn is_open(&mut self) -> bool {
        false
    }
}

/// What a POST over `network` says.
fn over(network: Fails) -> (Failure, Arrival) {
    let call = Call {
        url: "http://127.0.0.1:1/x",
        query: &[],
        body: Body::Form(&form()),
        bearer: "",
        header: None,
        timeout: None,
    };
    let agent = Agent::connecting(Reach::Anywhere, DefaultResolver::default(), network);

    agent.deliver(&call).map(drop).unwrap_err()
}

/// A computer that is off answers no connect with "host unreachable"; the same words on a
/// connection that stood say nothing of what already went out.
#[test]
fn only_what_fails_before_a_connection_stands_never_arrived() {
    for kind in [
        ErrorKind::HostUnreachable,
        ErrorKind::NetworkUnreachable,
        ErrorKind::ConnectionRefused,
        ErrorKind::ConnectionReset,
    ] {
        let cause = Cause::Io(kind);
        let never = (Failure::Unreachable, Arrival::Never);
        let maybe = (Failure::Unreachable, Arrival::Maybe);
        assert_eq!(over(Fails::Connecting(cause)), never, "{kind}");
        assert_eq!(over(Fails::Standing(cause)), maybe, "{kind}");
    }

    let late = over(Fails::Connecting(Cause::Late));
    assert_eq!(late, (Failure::TimedOut, Arrival::Never));
    let late = over(Fails::Standing(Cause::Late));
    assert_eq!(late, (Failure::TimedOut, Arrival::Maybe));
}

/// The handshake of TLS is part of connecting: no request left.
#[test]
fn a_failed_handshake_never_arrived() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/x", listener.local_addr().unwrap());
    // Hangs up without a word.
    std::thread::spawn(move || drop(listener.accept()));

    assert_eq!(lost(&url, None), (Failure::Unreachable, Arrival::Never));
}
