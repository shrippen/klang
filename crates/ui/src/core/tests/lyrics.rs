//! The words of a song as the pages get them.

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
