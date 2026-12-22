//! The words and the waveform of a song as the pages get them.

use super::*;

/// The demo has none: the page is told so, and of which song.
#[test]
fn a_song_without_lyrics_is_empty() {
    let (mut core, dir) = demo_core("lyrics");
    let id = core.load_lyrics("elbnebel-01");
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(
        reports(&updates),
        [report(id, Kind::Lyrics, Outcome::Empty)]
    );
    let words = updates.iter().find_map(|update| match update {
        Update::Browse(Browse::Lyrics(json)) => Some(json.as_str()),
        _ => None,
    });
    assert_eq!(words, Some(r#"{"id":"elbnebel-01","lines":[]}"#));
}

#[test]
fn a_demo_song_has_a_wave_named_for_it() {
    let (mut core, dir) = demo_core("wave");
    let id = core.load_wave("elbnebel-01");
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Wave, Outcome::Ok)]);
    let json = updates.iter().find_map(|update| match update {
        Update::Browse(Browse::Wave(json)) => Some(json.as_str()),
        _ => None,
    });
    let wave: serde_json::Value = serde_json::from_str(json.expect("no wave")).unwrap();
    assert_eq!(wave["id"], "elbnebel-01");
    assert!(wave["points"].as_array().is_some_and(|p| p.len() > 1));
}
