//! Every text of our QML says its format: without one Qt guesses, and markup in a song's, a
//! station's or a playlist's name would be carried out, also `<img src="file://…">`.

use std::path::Path;

const TEXTS: &[&str] = &[
    "QQC2.Label",
    "QQC2.TextArea",
    "Text",
    "TextEdit",
    "Kirigami.Heading",
    "Kirigami.LinkButton",
];
const FORMAT: &str = "textFormat:";
/// These take no format: their text goes through `tipText`.
const GUESSING: &[&str] = &["Kirigami.InlineMessage"];
const HARMLESS: &str = "KanteStyle.tipText(";
const TIP: &str = "QQC2.ToolTip.text:";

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
        let own = || own(&qml[at + 2..]);
        let bare = TEXTS.contains(&kind) && !own().contains(FORMAT)
            || GUESSING.contains(&kind) && !own().contains(HARMLESS);
        if !comment && bare {
            lines.push(qml[..at].matches('\n').count() + 1);
        }
    }
    lines
}

/// Whether the line gives a tool tip words as they are. Its own `text` is a button's, which
/// is a fixed word.
fn tips_as_is(line: &str) -> bool {
    line.split_once(TIP)
        .is_some_and(|(_, words)| words.trim() != "text" && !words.contains(HARMLESS))
}

#[test]
fn a_text_without_a_format_is_found() {
    let bare = "Item {\n  Text { text: a }\n  component Row: QQC2.Label {\n  Item { textFormat: b }\n  }\n}";
    assert_eq!(guessed(bare), [2, 3]);
    assert!(guessed("Text { textFormat: Text.PlainText; text: a }").is_empty());
    assert_eq!(guessed("Kirigami.InlineMessage {\n text: a\n}"), [1]);
    assert!(tips_as_is("    QQC2.ToolTip.text: song.title"));
    assert!(!tips_as_is("    QQC2.ToolTip.text: text"));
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
            let qml = std::fs::read_to_string(&path).unwrap();
            let tips = (1..).zip(qml.lines()).filter(|(_, line)| tips_as_is(line));
            let lines = guessed(&qml).into_iter().chain(tips.map(|(at, _)| at));
            bare.extend(lines.map(|line| format!("{}:{line}", path.display())));
        }
    }
    bare.sort();

    assert!(bare.is_empty(), "no textFormat: {bare:#?}");
}
