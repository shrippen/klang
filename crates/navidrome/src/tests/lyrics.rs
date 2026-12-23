//! The words of a song: line by line, and word by word with translation and transcription
//! (songLyrics version 2).

use super::*;

const LYRICS: &str = include_str!("../../tests/fixtures/lyrics.json");
const LYRICS_EMPTY: &str = include_str!("../../tests/fixtures/lyrics-empty.json");
const ENHANCED: &str = include_str!("../../tests/fixtures/lyrics-enhanced.json");

fn enhanced() -> Lyrics {
    let fake = Fake::default().json("getLyricsBySongId", ENHANCED);
    fake.client().lyrics("s-1").unwrap()
}

fn word(text: &str, at_s: f64, end_s: Option<f64>) -> Word {
    Word {
        text: text.into(),
        at_s,
        end_s,
    }
}

#[test]
fn the_server_is_asked_for_the_enhanced_words() {
    let fake = Fake::default().json("getLyricsBySongId", ENHANCED);
    fake.client().lyrics("s-1").unwrap();

    assert_eq!(fake.param("enhanced").as_deref(), Some("true"));
}

/// Untimed text joins the piece before it, at the start the first one; offsets are bytes;
/// the text's offset holds for the words too.
#[test]
fn words_cover_the_whole_line() {
    let line = &enhanced().lines[0];

    assert_eq!(
        line.words,
        [
            word("Über Dächer geht ", 1.4, Some(2.0)),
            word("der ", 2.5, None),
            word("Föhn", 3.0, Some(4.0)),
        ]
    );
}

/// An offset inside a letter or past the end: that line is timed as a whole.
#[test]
fn a_broken_offset_leaves_the_line_without_words() {
    let lines = enhanced().lines;

    for (line, at) in [(1, 5.0), (2, 9.0)] {
        assert_eq!(lines[line].words, []);
        assert_eq!(lines[line].at_s, Some(at));
    }
    assert_eq!(lines[1].text, "Kühle Möwen");
}

/// Of several voices the first, the main one; its last word ends with its line.
#[test]
fn of_several_voices_the_main_one_is_the_line() {
    let line = &enhanced().lines[3];

    assert_eq!(line.text, "Ruf mich");
    assert_eq!(
        line.words,
        [
            word("Ruf ", 13.0, Some(13.5)),
            word("mich", 13.6, Some(15.0)),
        ]
    );
}

/// A translation listed first is not the text. Lines match by time, else by their place
/// where both texts have as many lines.
#[test]
fn translations_and_transcription_stand_beside_their_line() {
    let lines = enhanced().lines;
    let beside = |line: usize| {
        let translations = &lines[line].also.translations;
        let one = |t: &Translation| format!("{}: {}", t.lang, t.text);
        translations.iter().map(one).collect::<Vec<_>>()
    };

    assert_eq!(lines.len(), 4);
    assert_eq!(
        beside(0),
        ["eng: Warm wind over the roofs", "fra: Vent chaud"]
    );
    assert_eq!(beside(1), ["eng: Cool gulls", "fra: Mouettes"]);
    assert_eq!(beside(2), ["fra: Une ligne"]);
    assert_eq!(beside(3), ["fra: Appelle-moi"]);

    let pronounced: Vec<_> = lines
        .iter()
        .map(|l| l.also.pronunciation.as_deref())
        .collect();
    assert_eq!(
        pronounced,
        [Some("y:ber dexer"), None, None, Some("ru:f mic")]
    );
}

/// Both texts are timed and as long, but one line has no translation: it gets none, not the
/// next line's.
#[test]
fn a_timed_translation_goes_by_time_only() {
    let body = r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
        {"kind":"main","lang":"eng","synced":true,"line":[{"start":1000,"value":"One"},
            {"start":5000,"value":"Two"},{"start":9000,"value":"Three"}]},
        {"kind":"translation","lang":"deu","synced":true,"line":[{"start":1000,"value":"Eins"},
            {"start":9000,"value":"Drei"},{"start":13000,"value":"Vier"}]}]}}}"#;
    let fake = Fake::default().json("getLyricsBySongId", body);
    let lines = fake.client().lyrics("s-1").unwrap().lines;

    let first = |line: &Line| line.also.translations.first().map(|t| t.text.clone());
    let texts: Vec<_> = lines.iter().map(first).collect();
    assert_eq!(texts, [Some("Eins".into()), None, Some("Drei".into())]);
}

/// A server without the extension answers as before.
#[test]
fn a_server_without_words_sends_lines_only() {
    let fake = Fake::default().json("getLyricsBySongId", LYRICS);
    let lines = fake.client().lyrics("s-1").unwrap().lines;

    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|line| line.words.is_empty()));
    assert!(lines.iter().all(|line| line.also == Also::default()));
}

/// Of a plain and a timed text the timed one; its offset lets the lines come earlier.
#[test]
fn lyrics_are_the_timed_ones() {
    let fake = Fake::default().json("getLyricsBySongId", LYRICS);
    let lyrics = fake.client().lyrics("s-1").unwrap();

    let at: Vec<_> = lyrics.lines.iter().map(|line| line.at_s).collect();
    assert_eq!(at, [Some(0.0), Some(12.0), Some(17.75)]);
    assert_eq!(lyrics.lines[1].text, "");
    assert_eq!(lyrics.lines[2].text, "Nobody at the wheel");
    assert_eq!(fake.param("id").as_deref(), Some("s-1"));
}

/// Times a server writes into an unsynced text mean nothing.
#[test]
fn plain_lyrics_have_no_times() {
    let body = LYRICS.replace("\"synced\":true", "\"synced\":false");
    let fake = Fake::default().json("getLyricsBySongId", &body);
    let lyrics = fake.client().lyrics("s-1").unwrap();
    assert_eq!(lyrics.lines.len(), 2);

    let one = r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
        {"lang":"xxx","synced":false,"line":[{"start":0,"value":"Words"}]}]}}}"#;
    let fake = Fake::default().json("getLyricsBySongId", one);
    assert_eq!(fake.client().lyrics("s-1").unwrap().lines[0].at_s, None);
}

#[test]
fn no_words_are_no_lyrics() {
    let fake = Fake::default().json("getLyricsBySongId", LYRICS_EMPTY);
    assert_eq!(fake.client().lyrics("s-1").unwrap(), Lyrics::default());

    let blank = r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
        {"lang":"xxx","synced":false,"line":[{"value":" "}]}]}}}"#;
    let fake = Fake::default().json("getLyricsBySongId", blank);
    assert_eq!(fake.client().lyrics("s-1").unwrap(), Lyrics::default());
}
