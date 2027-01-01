//! Against a listener on this machine: what goes over the wire, and what comes back.

use std::sync::Mutex;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use klang_http::testing::{Answer, Seen, ok, redirect, server};

use super::*;
use crate::client::Config;
use crate::rules::{Condition, Field, Op, Value};

mod songs;

const PASSWORD: &str = "hunter2-secret";
const LOGIN: &str = r#"{"token":"first-token"}"#;
const SMART: &str =
    r#"{"name":"Folk","rules":{"all":[{"is":{"genre":"Folk"}}]},"path":"","sync":false}"#;
const FOREIGN: &str = r#"{"name":"Odd","rules":{"all":[{"is":{"comment":"x"}}]}}"#;
const FILE: &str = r#"{"name":"File","rules":{"all":[{"is":{"genre":"Folk"}}]},"path":"/music/a.nsp","sync":true}"#;
const PLAIN: &str = r#"{"name":"Mine","rules":null}"#;
const CREATED: &str = r#"{"id":"new-1"}"#;
const FILLED: &str =
    r#"{"subsonic-response":{"status":"ok","playlist":{"id":"new-1","name":"Folk"}}}"#;

fn client_of(replies: Vec<Answer>) -> (Client, Receiver<Seen>) {
    let (port, seen) = server(Duration::ZERO, replies);
    let config = Config {
        url: format!("http://127.0.0.1:{port}"),
        user: "ada".to_string(),
        password: PASSWORD.to_string(),
    };

    (Client::new(&config).unwrap(), seen)
}

/// A server that stays on http: before each sign-in it is asked where it leads.
fn client(replies: Vec<Answer>) -> (Client, Receiver<Seen>) {
    let mut all = Vec::new();
    for (at, reply) in replies.into_iter().enumerate() {
        if at == 0 || reply.1.contains(r#""token""#) {
            all.push(status("405 Method Not Allowed", ""));
        }
        all.push(reply);
    }

    let (client, seen) = client_of(all);
    client.follow_consent(yes(&client.inner.base, SignInFor::Plays));

    (client, seen)
}

/// A yes to `url` for `purpose`, and to nothing else.
fn yes(url: &str, purpose: SignInFor) -> Consent {
    let url = url.to_string();
    Arc::new(move |asked| {
        if asked == purpose {
            url.clone()
        } else {
            String::new()
        }
    })
}

fn status(line: &str, body: &'static str) -> Answer {
    (line.to_string(), body)
}

fn folk() -> Rules {
    Rules {
        conditions: vec![Condition {
            field: Field::Genre,
            op: Op::Is,
            value: Value::Text("Folk".to_string()),
            to: None,
        }],
        ..Rules::default()
    }
}

/// What arrived but for the questions where the address leads.
fn lines(seen: &Receiver<Seen>) -> Vec<Seen> {
    seen.try_iter()
        .filter(|sent| sent.line != "GET /auth/login HTTP/1.1")
        .collect()
}

#[test]
fn it_signs_in_once_and_sends_the_token() {
    let (client, seen) = client(vec![ok(LOGIN), ok(SMART), ok(SMART)]);

    let list = client.smart_list("p1").unwrap();
    client.smart_list("p1").unwrap();

    assert_eq!(list.name, "Folk");
    assert_eq!(list.rules, Some(folk()));
    let sent = lines(&seen);
    assert_eq!(sent[0].line, "POST /auth/login HTTP/1.1");
    assert!(sent[0].body.contains(r#""username":"ada""#));
    assert_eq!(sent[1].line, "GET /api/playlist/p1 HTTP/1.1");
    assert!(
        sent[1]
            .headers
            .contains("x-nd-authorization: bearer first-token")
    );
    assert_eq!(sent.len(), 3);
}

/// The password waits until it is known where the address leads.
#[test]
fn a_server_that_leads_to_https_gets_no_password_over_http() {
    // Nothing listens on port 1.
    let (client, seen) = client_of(vec![redirect(301, "https://127.0.0.1:1/auth/login")]);

    assert_eq!(client.check_rules_access(), Err(Error::Unreachable));

    let sent: Vec<Seen> = seen.try_iter().collect();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].line, "GET /auth/login HTTP/1.1");
    assert!(!sent[0].body.contains(PASSWORD), "{}", sent[0].body);
}

/// Over http the password is readable: it goes out only once the person said so.
#[test]
fn a_plain_sign_in_waits_for_a_yes() {
    let open = || status("405 Method Not Allowed", "");
    let (client, seen) = client_of(vec![open(), open(), open(), open(), ok(LOGIN), ok(SMART)]);

    let own = client.inner.base.clone();
    let said = Arc::new(Mutex::new(String::new()));
    let now = said.clone();
    client.follow_consent(Arc::new(move |_| now.lock().unwrap().clone()));
    let say = |url: &str| *said.lock().unwrap() = url.to_string();
    assert_eq!(client.login_needs_yes(SignInFor::Plays), Ok(Some(own)));
    assert_eq!(client.smart_list("p1"), Err(Error::PlainLogin));
    // A yes to another server is none to this one.
    say("http://other.lan");
    assert_eq!(client.create_smart("x", &folk()), Err(Error::PlainLogin));
    let asked: Vec<Seen> = seen.try_iter().collect();
    assert_eq!(asked.len(), 3);
    assert!(asked.iter().all(|sent| !sent.body.contains(PASSWORD)));

    say(&format!("{}/", client.inner.base));
    assert_eq!(client.login_needs_yes(SignInFor::Plays), Ok(None));
    assert!(client.smart_list("p1").is_ok());

    // Taken back: the token held is not used on.
    say("");
    assert_eq!(client.smart_list("p1"), Err(Error::PlainLogin));
}

#[test]
fn a_server_on_https_needs_no_yes() {
    let config = Config {
        url: "https://127.0.0.1:1".to_string(),
        user: "ada".to_string(),
        password: PASSWORD.to_string(),
    };
    assert_eq!(
        Client::new(&config)
            .unwrap()
            .login_needs_yes(SignInFor::Plays),
        Ok(None)
    );

    let (led, _seen) = client_of(vec![redirect(301, "https://127.0.0.1:1/auth/login")]);
    assert_eq!(
        led.login_needs_yes(SignInFor::Plays),
        Err(Error::Unreachable)
    );
}

/// Led where klang does not follow, or in circles: it is not a server that stays on http.
#[test]
fn a_server_that_leads_elsewhere_gets_no_password() {
    let circle = || redirect(302, "/auth/login");
    let elsewhere = [
        vec![redirect(301, "https://music.example.invalid/auth/login")],
        vec![redirect(301, "http://music.example.invalid/auth/login")],
        vec![redirect(303, "https://127.0.0.1:1/auth/login")],
        vec![circle(), circle(), circle(), circle()],
        vec![redirect(302, "/sso/login"), ok("")],
    ];

    for mut replies in elsewhere {
        replies.push(ok(LOGIN));
        let (client, seen) = client_of(replies);

        assert_eq!(client.check_rules_access(), Err(Error::LedAway));
        assert!(
            seen.try_iter()
                .all(|sent| sent.line.starts_with("GET") && !sent.body.contains(PASSWORD))
        );
    }
}

#[test]
fn an_https_address_that_is_not_the_sign_in_gets_nothing() {
    let (client, seen) = client_of(vec![redirect(301, "https://127.0.0.1:1/")]);

    assert!(client.check_rules_access().is_err());

    assert!(
        lines(&seen)
            .iter()
            .all(|sent| !sent.body.contains(PASSWORD))
    );
}

#[test]
fn a_token_the_server_sends_along_is_used_next() {
    let renewed = status("200 OK\r\nx-nd-authorization: next-token", SMART);
    let (client, seen) = client(vec![ok(LOGIN), renewed, ok(SMART)]);

    client.smart_list("p1").unwrap();
    client.smart_list("p1").unwrap();

    assert!(lines(&seen)[2].headers.contains("bearer next-token"));
}

#[test]
fn an_old_token_is_renewed_once() {
    let refused = || status("401 Unauthorized", r#"{"error":"Not authenticated"}"#);
    let second = r#"{"token":"second-token"}"#;
    let (client, seen) = client(vec![
        ok(LOGIN),
        ok(SMART),
        refused(),
        ok(second),
        ok(SMART),
        refused(),
        ok(second),
        refused(),
    ]);

    client.smart_list("p1").unwrap();
    client.smart_list("p1").unwrap();
    assert_eq!(client.smart_list("p1"), Err(Error::Auth));

    let sent = lines(&seen);
    assert_eq!(sent[3].line, "POST /auth/login HTTP/1.1");
    assert!(sent[4].headers.contains("bearer second-token"));
    assert_eq!(sent.len(), 8);
}

#[test]
fn a_refused_sign_in_says_no_secret() {
    let echoed = r#"{"error":"Invalid hunter2-secret"}"#;
    let (client, _seen) = client(vec![status("401 Unauthorized", echoed)]);

    let error = client.check_rules_access().unwrap_err();

    assert_eq!(error, Error::Auth);
    assert!(!format!("{error} {error:?}").contains(PASSWORD));
}

#[test]
fn rules_klang_cannot_express_are_never_written() {
    for body in [FOREIGN, FILE, PLAIN] {
        let (client, seen) = client(vec![ok(LOGIN), ok(body), ok(body)]);

        assert_eq!(client.smart_list("p1").unwrap().rules, None, "{body}");
        let written = client.update_smart("p1", "x", &folk());

        assert_eq!(written, Err(Error::ForeignRules), "{body}");
        assert!(
            lines(&seen)
                .iter()
                .all(|sent| !sent.line.starts_with("PUT"))
        );
    }
}

#[test]
fn a_change_puts_name_and_rules_and_fills_the_list() {
    let (client, seen) = client(vec![ok(LOGIN), ok(SMART), ok(SMART), ok(FILLED)]);

    client.update_smart("p1", "Folk 2", &folk()).unwrap();

    let sent = lines(&seen);
    assert_eq!(sent[2].line, "PUT /api/playlist/p1 HTTP/1.1");
    let body: serde_json::Value = serde_json::from_str(&sent[2].body).unwrap();
    assert_eq!(body["name"], "Folk 2");
    assert_eq!(body["rules"]["all"][0]["is"]["genre"], "Folk");
    assert!(body.get("public").is_none() && body.get("comment").is_none());
    assert_eq!(sent[3].line, "POST /rest/getPlaylist HTTP/1.1");
}

#[test]
fn a_new_list_is_posted_private_and_filled() {
    let (client, seen) = client(vec![ok(LOGIN), ok(CREATED), ok(FILLED)]);

    assert_eq!(client.create_smart("Folk", &folk()).unwrap(), "new-1");

    let sent = lines(&seen);
    assert_eq!(sent[1].line, "POST /api/playlist HTTP/1.1");
    let body: serde_json::Value = serde_json::from_str(&sent[1].body).unwrap();
    assert_eq!(
        (body["name"].clone(), body["public"].clone()),
        ("Folk".into(), false.into())
    );
}

#[test]
fn incomplete_rules_ask_nothing_of_the_server() {
    let (client, seen) = client(Vec::new());

    let written = client.create_smart("x", &Rules::default());

    assert_eq!(written, Err(Error::BadRules));
    assert!(lines(&seen).is_empty());
}

const SCROBBLES: &str = include_str!("../../../tests/fixtures/scrobbles.json");

#[test]
fn the_plays_of_a_span_are_asked_with_the_token() {
    let (client, seen) = client(vec![ok(LOGIN), ok(SCROBBLES)]);

    let heard = client.scrobbled(100, 200).unwrap();

    let play = |song_id: &str, at| Scrobbled {
        song_id: song_id.to_string(),
        at,
    };
    assert_eq!(
        heard,
        [play("so-1", 1_793_650_000), play("so-2", 1_793_650_200)]
    );
    let sent = lines(&seen);
    assert_eq!(
        sent[1].line,
        "GET /api/scrobble?from=100&to=200&_start=0&_end=5000&_sort=id&_order=ASC HTTP/1.1"
    );
    assert!(
        sent[1]
            .headers
            .contains("x-nd-authorization: bearer first-token")
    );
}

/// A page that comes full is followed by the next one.
#[test]
fn a_full_page_leads_to_the_next() {
    let row = r#"{"id":1,"mediaFileId":"so-1","submissionTime":5}"#;
    let full = format!("[{}]", vec![row; 5000].join(","));
    let full: &'static str = full.leak();
    let (client, seen) = client(vec![ok(LOGIN), ok(full), ok(SCROBBLES)]);

    assert_eq!(client.scrobbled(0, 9).unwrap().len(), 5002);

    let sent = lines(&seen);
    assert!(
        sent[2].line.contains("_start=5000&_end=10000"),
        "{}",
        sent[2].line
    );
    assert_eq!(sent.len(), 3);
}

/// Before 0.64 the address is not there; that is not a server out of reach.
#[test]
fn an_older_server_says_not_found() {
    let gone = status("404 Not Found", "404 page not found");
    let (client, _seen) = client(vec![ok(LOGIN), gone]);
    assert_eq!(client.scrobbled(0, 9), Err(Error::NotFound));

    // Nothing listens on port 1.
    let config = Config {
        url: "https://127.0.0.1:1".to_string(),
        user: "ada".to_string(),
        password: PASSWORD.to_string(),
    };
    let away = Client::new(&config).unwrap();
    assert_eq!(away.scrobbled(0, 9), Err(Error::Unreachable));
}

#[test]
fn over_http_nothing_is_asked_without_a_yes() {
    let (client, seen) = client_of(vec![status("405 Method Not Allowed", "")]);

    assert_eq!(client.scrobbled(0, 9), Err(Error::PlainLogin));

    assert!(seen.try_iter().all(|sent| !sent.body.contains(PASSWORD)));
}

/// A proxy that lets only `/rest` through: that is no old server.
#[test]
fn a_sign_in_that_is_not_there_is_no_old_server() {
    let gone = status("404 Not Found", "404 page not found");
    let (client, _seen) = client(vec![gone]);

    let why = client.scrobbled(0, 9).unwrap_err();

    assert_ne!(why, Error::NotFound);
    assert!(why.to_string().contains("/auth"), "{why}");
}

/// The yes for the rules, as klang 0.1 asked it, sends the password for nothing else; nor
/// is the token it brought used for the plays.
#[test]
fn a_yes_for_rules_reads_no_plays() {
    let probe = || status("405 Method Not Allowed", "");
    let replies = vec![probe(), probe(), probe(), ok(LOGIN), ok(SMART), probe()];
    let (client, seen) = client_of(replies);
    client.follow_consent(yes(&client.inner.base, SignInFor::Rules));
    let asks = Ok(Some(client.inner.base.clone()));

    assert_eq!(client.login_needs_yes(SignInFor::Plays), asks);
    assert_eq!(client.scrobbled(0, 9), Err(Error::PlainLogin));
    client.smart_list("p1").unwrap();
    assert_eq!(client.login_needs_yes(SignInFor::Plays), asks);
    assert_eq!(client.scrobbled(0, 9), Err(Error::PlainLogin));

    let signed_in = seen.try_iter();
    let signed_in = signed_in.filter(|sent| sent.line == "POST /auth/login HTTP/1.1");
    assert_eq!(signed_in.count(), 1);
}

/// A server without the sign-in is not worth a yes: the person is not asked, and even with
/// one the password stays here.
#[test]
fn a_sign_in_that_is_not_there_asks_for_no_yes() {
    let gone = || status("404 Not Found", "404 page not found");
    let (client, seen) = client_of(vec![gone(), gone()]);

    assert_eq!(
        client.login_needs_yes(SignInFor::Plays),
        Err(Error::NoLogin)
    );
    client.follow_consent(yes(&client.inner.base, SignInFor::Plays));
    assert_eq!(client.scrobbled(0, 9), Err(Error::NoLogin));

    assert!(seen.try_iter().all(|sent| !sent.body.contains(PASSWORD)));
}

/// Where the server itself leads from http to https, that address can be offered.
#[test]
fn a_server_names_its_https_address() {
    let (client, seen) = client_of(vec![redirect(301, "https://127.0.0.1:1/rest/ping")]);
    // Nothing listens on port 1: an address that does not answer is none to offer.
    assert_eq!(client.secure_base(), None);
    let sent: Vec<Seen> = seen.try_iter().collect();
    assert_eq!(sent[0].line, "GET /rest/ping HTTP/1.1");

    let (client, _seen) = client_of(vec![ok("{}")]);
    assert_eq!(client.secure_base(), None);
}

#[test]
fn only_http_over_a_network_is_readable() {
    let readable = |url: &str| {
        let config = Config {
            url: url.to_string(),
            user: "ada".to_string(),
            password: PASSWORD.to_string(),
        };
        Client::new(&config).unwrap().is_readable()
    };

    assert!(readable("http://music.lan:4533"));
    assert!(readable("http://192.168.1.4/music"));
    assert!(!readable("https://music.lan"));
    // This computer: nothing crosses a network.
    assert!(!readable("http://localhost:4533"));
    assert!(!readable("http://127.0.0.1:4533"));
    assert!(!readable("http://[::1]:4533/music"));
    assert!(readable("http://localhost.example"));
}
