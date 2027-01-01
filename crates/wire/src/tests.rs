use std::collections::HashSet;
use std::io::Cursor;

use super::*;

mod messages;
mod protocol;
mod variants;

/// Every load's report carries the kind it is told by, and every kind has a load.
#[test]
fn every_load_has_its_kind() {
    for (load, kind) in messages::loads() {
        assert_eq!(load.kind().name(), kind, "{load:?}");
    }

    let loaded: HashSet<Kind> = messages::loads()
        .iter()
        .map(|(load, _)| load.kind())
        .collect();
    let missing: Vec<&Kind> = Kind::ALL
        .iter()
        .filter(|kind| !loaded.contains(kind))
        .collect();
    assert!(missing.is_empty(), "none in loads() for {missing:?}");
}

/// QML tells loads apart by name: every kind needs one of its own.
#[test]
fn every_kind_has_a_name_of_its_own() {
    let names: HashSet<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
    assert!(!names.contains(""), "a kind without a name");
    assert_eq!(names.len(), Kind::ALL.len(), "two kinds share a name");
}

#[test]
fn finished_json_rides_along_unescaped() {
    let mut wire = Vec::new();
    let value = Json::new("{\"a\":\n1}".into());
    send(&mut wire, &Reply::Json(value)).unwrap();
    assert_eq!(wire, b"{\"Json\":{\"a\": 1}}\n");
}

#[test]
fn text_that_is_no_json_becomes_null() {
    assert_eq!(Json::new("{".into()).text(), "null");
}

#[test]
fn no_number_stays_no_number() {
    let mut wire = Vec::new();
    send(&mut wire, &Transport::Seek { seconds: f64::NAN }).unwrap();
    let read = Lines::new(Cursor::new(wire)).read::<Transport>().unwrap();
    assert!(matches!(read, Some(Transport::Seek { seconds }) if seconds.is_nan()));
}

#[test]
fn a_broken_line_is_reported_without_what_it_said() {
    let line = "{\"Do\":{\"SetSetting\":{\"key\":\"navidrome.password\",\"value\":\"hunter2\"}}\n";
    let why = Lines::new(Cursor::new(line))
        .read::<ToService>()
        .unwrap_err();
    assert!(matches!(why, FrameError::Broken { .. }));
    assert!(!format!("{why} {why:?}").contains("hunter2"));

    let wrong = "{\"Do\":\"hunter2\"}\n";
    let why = Lines::new(Cursor::new(wrong))
        .read::<ToService>()
        .unwrap_err();
    assert!(!format!("{why} {why:?}").contains("hunter2"));
}

#[test]
fn half_a_line_is_cut_off() {
    let mut lines = Lines::new(Cursor::new(
        "{\"Do\":{\"Transport\":\"Pause\"}}\n{\"Do\":\"Pau",
    ));
    let first = lines.read::<ToService>();
    assert_eq!(
        first,
        Ok(Some(ToService::Do(Command::Transport(Transport::Pause))))
    );
    assert_eq!(lines.read::<ToService>(), Err(FrameError::Cut));
}

/// QML's words for the choices and what each means; a word nobody knows falls to the last
/// arm of its `parse`, and case counts.
#[test]
fn each_word_means_one_choice() {
    fn read<T: PartialEq + std::fmt::Debug>(parse: fn(&str) -> T, table: &[(&str, T)]) {
        for (word, meant) in table {
            assert_eq!(parse(word), *meant, "{word:?}");
        }
    }

    read(
        SleepKind::parse,
        &[
            ("after", SleepKind::After),
            ("song", SleepKind::Song),
            ("off", SleepKind::Off),
            ("", SleepKind::Off),
            ("Song", SleepKind::Off),
        ],
    );
    read(
        Repeat::parse,
        &[
            ("one", Repeat::One),
            ("all", Repeat::All),
            ("off", Repeat::Off),
            ("", Repeat::Off),
            ("All", Repeat::Off),
        ],
    );
    read(
        Spot::parse,
        &[
            ("next", Spot::Next),
            ("end", Spot::End),
            ("", Spot::End),
            ("Next", Spot::End),
        ],
    );
    // A mark takes an unknown word for a song; a radio has none to start from a song.
    read(
        What::parse,
        &[
            ("song", What::Song),
            ("album", What::Album),
            ("artist", What::Artist),
            ("", What::Song),
            ("Album", What::Song),
        ],
    );
}

#[test]
fn a_token_that_is_too_long_or_holds_a_nul_is_dropped() {
    let longest = "t".repeat(TOKEN_MAX);
    assert_eq!(usable_token(Some(longest.clone())), Some(longest.clone()));
    assert_eq!(usable_token(Some(longest + "t")), None);
    assert_eq!(usable_token(Some("a\0b".into())), None);
    assert_eq!(usable_token(Some(String::new())), None);
    assert_eq!(usable_token(None), None);
}

/// QML gets the click of a `Show` as `--at` takes it.
#[test]
fn a_shows_click_is_a_word_for_qml() {
    let at = Some((-5, 30));
    assert_eq!(Show::Mini { at }.at(), "-5,30");
    assert_eq!(Show::Mini { at: None }.at(), "");
    assert_eq!(Show::Window.at(), "");
}

/// What two versions of klang say first: these spellings are for good.
#[test]
fn the_greeting_of_versions_is_spelled_for_good() {
    let mut wire = Vec::new();
    send(&mut wire, &ToWindow::Welcome { protocol: 1 }).unwrap();
    send(&mut wire, &ToService::MakeWay).unwrap();
    send(&mut wire, &ToWindow::Taken).unwrap();
    assert_eq!(
        wire,
        b"{\"Welcome\":{\"protocol\":1}}\n\"MakeWay\"\n\"Taken\"\n"
    );

    // A later one says more.
    let later = b"{\"Welcome\":{\"protocol\":7,\"build\":\"x\"}}\n";
    let read = Lines::new(Cursor::new(later)).read::<ToWindow>().unwrap();
    assert_eq!(read, Some(ToWindow::Welcome { protocol: 7 }));
}
