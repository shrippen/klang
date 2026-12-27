//! Against a listener on this machine: what goes over the wire, and what comes back.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use klang_http::testing::{Answer, Seen, ok, server};

use super::*;
use crate::client::Config;
use crate::rules::{Condition, Field, Op, Value};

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

fn client(replies: Vec<Answer>) -> (Client, Receiver<Seen>) {
    let (port, seen) = server(Duration::ZERO, replies);
    let config = Config {
        url: format!("http://127.0.0.1:{port}"),
        user: "ada".to_string(),
        password: PASSWORD.to_string(),
    };

    (Client::new(&config).unwrap(), seen)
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

fn lines(seen: &Receiver<Seen>) -> Vec<Seen> {
    seen.try_iter().collect()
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
