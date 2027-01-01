//! The wording of every message, pinned in `fixtures/protocol-<PROTOCOL>.yaml`: window and
//! service are two programs and may come from different builds.
//!
//! `PROTOCOL` goes up when a side of the version before would misread or reject a message:
//! a new variant is rejected, an added field that it reads over (and that has a default
//! here) is not, and only its line changes. The first change after a release that needs it
//! takes a new number and file (`onDay` made it 2 after 0.1.0); until that one is released,
//! further changes join its file.

use std::fmt::Debug;
use std::io::Cursor;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::messages;
use super::variants::{ALL, Seen, Variants};
use crate::*;

/// The file's two lists; each entry is one message's line on the socket, which is YAML too.
const TO_SERVICE: &str = "to-service:";
const TO_WINDOW: &str = "to-window:";
const ENTRY: &str = "- ";

fn file() -> String {
    let folder = env!("CARGO_MANIFEST_DIR");
    let path = format!("{folder}/fixtures/protocol-{PROTOCOL}.yaml");
    std::fs::read_to_string(&path).unwrap_or_else(|why| {
        panic!("{path}: {why}. A new PROTOCOL needs a file of its own.");
    })
}

/// The entries below `list`, up to the next one.
fn entries<'a>(file: &'a str, list: &str) -> Vec<&'a str> {
    file.lines()
        .skip_while(|line| *line != list)
        .skip(1)
        .take_while(|line| line.starts_with(ENTRY) || line.is_empty())
        .filter_map(|line| line.strip_prefix(ENTRY))
        .collect()
}

fn written<T: Serialize>(message: &T) -> String {
    let mut wire = Vec::new();
    send(&mut wire, message).unwrap();
    assert_eq!(wire.pop(), Some(b'\n'));
    String::from_utf8(wire).unwrap()
}

/// Whether `new` is `old` with lines put in, none changed, moved or taken out.
fn only_added(old: &[&str], new: &[String]) -> bool {
    let mut new = new.iter();
    old.iter().all(|line| new.any(|other| other == line))
}

fn pinned<T>(messages: &[T], list: &str)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let file = file();
    let pinned = entries(&file, list);
    let spelled: Vec<String> = messages.iter().map(written).collect();

    if !only_added(&pinned, &spelled) {
        let gone = pinned
            .iter()
            .zip(&spelled)
            .find(|(old, new)| *old != new)
            .map_or_else(
                || "lines at the end are no longer written".into(),
                |(old, new)| format!("pinned:  {old}\nwritten: {new}"),
            );
        panic!(
            "the wording of a message of protocol {PROTOCOL} changed ({list})\n{gone}\n\
             If the version before would misread or reject it, PROTOCOL must go up and the \
             new wording go into a new file, fixtures/protocol-<PROTOCOL>.yaml. Otherwise \
             change its line in this one."
        );
    }

    let missing: Vec<String> = spelled
        .iter()
        .filter(|line| !pinned.contains(&line.as_str()))
        .map(|line| format!("{ENTRY}{line}"))
        .collect();
    assert!(
        spelled.len() == pinned.len(),
        "missing in fixtures/protocol-{PROTOCOL}.yaml under {list}, in the order of \
         messages.rs:\n{}\nIf {PROTOCOL} is released already and its side would reject them \
         (a new variant), PROTOCOL must go up first, with a new file.",
        missing.join("\n")
    );

    for (message, line) in messages.iter().zip(pinned) {
        let read = Lines::new(Cursor::new(format!("{line}\n"))).read::<T>();
        assert_eq!(read.ok().flatten().as_ref(), Some(message), "{line}");
    }
}

#[test]
fn every_request_keeps_its_wording() {
    pinned(&messages::to_service(), TO_SERVICE);
}

#[test]
fn every_answer_and_update_keeps_its_wording() {
    pinned(&messages::to_window(), TO_WINDOW);
}

#[test]
fn every_variant_has_a_message() {
    let mut seen = Seen::new();
    for message in messages::to_service() {
        message.note(&mut seen);
    }
    for message in messages::to_window() {
        message.note(&mut seen);
    }

    let missing: Vec<&&str> = ALL.iter().filter(|name| !seen.contains(*name)).collect();
    assert!(
        missing.is_empty(),
        "no message with {missing:?}: add one to messages.rs and its line to the file"
    );
}
