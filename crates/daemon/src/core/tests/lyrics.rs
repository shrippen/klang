//! The words, the waveform and the bar grid of a song as the pages get them.

use super::*;
use klang_wire::Page;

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
    let words = updates.iter().find_map(|u| value_of(u, page(Page::Lyrics)));
    assert_eq!(words, Some(r#"{"id":"elbnebel-01","lines":[]}"#));
}

#[test]
fn a_demo_song_has_a_wave_named_for_it() {
    let (mut core, dir) = demo_core("wave");
    let id = core.load_wave("elbnebel-01");
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Wave, Outcome::Ok)]);
    let json = updates.iter().find_map(|u| value_of(u, page(Page::Wave)));
    let wave: serde_json::Value = serde_json::from_str(json.expect("no wave")).unwrap();
    assert_eq!(wave["id"], "elbnebel-01");
    assert!(wave["points"].as_array().is_some_and(|p| p.len() > 1));
}

#[test]
fn a_demo_song_has_a_grid_named_for_it() {
    let (mut core, dir) = demo_core("grid");
    let id = core.load_grid("deep-water-01");
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Grid, Outcome::Ok)]);
    let json = updates.iter().find_map(|u| value_of(u, page(Page::Grid)));
    let grid: serde_json::Value = serde_json::from_str(json.expect("no grid")).unwrap();
    assert_eq!(grid["id"], "deep-water-01");
    let bars = grid["bars"].as_array().expect("bars").len();
    assert!(bars > 8 && grid["loudness"].as_array().is_some_and(|l| l.len() == bars));
}

/// An ambient piece has no beat to count: told as empty, no error.
#[test]
fn a_song_without_a_beat_has_an_empty_grid() {
    let (mut core, dir) = demo_core("no-grid");
    let id = core.load_grid("elbnebel-01");
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Grid, Outcome::Empty)]);
}
