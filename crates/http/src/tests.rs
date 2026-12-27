use super::testing::{Answer, ok, redirect, server};
use super::*;

const NO_WAIT: Duration = Duration::ZERO;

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
