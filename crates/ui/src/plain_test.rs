//! Every text of our QML says its format: without one Qt guesses, and markup in a song's, a
//! station's or a playlist's name would be carried out, also `<img src="file://…">`.

use std::path::Path;

const TEXTS: &[&str] = &[
    "QQC2.Label",
    "QQC2.TextArea",
    "Text",
    "TextEdit",
    "Kirigami.Heading",
];
const FORMAT: &str = "textFormat:";

/// What stands in the element that opens at the end of `head`, without its children.
fn own(rest: &str) -> String {
    let mut depth = 1;
    let mut own = String::new();
    for c in rest.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth == 1 => own.push(c),
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    own
}

/// The lines (from 1) whose text element names no format.
fn guessed(qml: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for (at, _) in qml.match_indices(" {") {
        let line = qml[..at].rsplit('\n').next().unwrap_or_default();
        let kind = line.rsplit(' ').next().unwrap_or_default();
        let comment = line.trim_start().starts_with("//");
        if !comment && TEXTS.contains(&kind) && !own(&qml[at + 2..]).contains(FORMAT) {
            lines.push(qml[..at].matches('\n').count() + 1);
        }
    }
    lines
}

#[test]
fn a_text_without_a_format_is_found() {
    let bare = "Item {\n  Text { text: a }\n  component Row: QQC2.Label {\n  Item { textFormat: b }\n  }\n}";
    assert_eq!(guessed(bare), [2, 3]);
    assert!(guessed("Text { textFormat: Text.PlainText; text: a }").is_empty());
}

#[test]
fn no_text_leaves_its_format_to_a_guess() {
    let mut bare = Vec::new();
    for folder in ["qml", "qml/modes"] {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "qml") {
                continue;
            }
            let lines = guessed(&std::fs::read_to_string(&path).unwrap());
            bare.extend(
                lines
                    .into_iter()
                    .map(|line| format!("{}:{line}", path.display())),
            );
        }
    }
    bare.sort();

    assert!(bare.is_empty(), "no textFormat: {bare:#?}");
}
