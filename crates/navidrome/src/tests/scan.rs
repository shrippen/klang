//! `getScanStatus`, for the number of songs.

use super::*;

const IDLE: &str = include_str!("../../tests/fixtures/scanstatus-idle.json");
const RUNNING: &str = include_str!("../../tests/fixtures/scanstatus-running.json");

#[test]
fn the_number_of_songs_counts_only_while_no_scan_runs() {
    let idle = Fake::default().json("getScanStatus", IDLE);
    let running = Fake::default().json("getScanStatus", RUNNING);

    assert_eq!(idle.client().song_count(), Ok(Some(1234)));
    assert_eq!(running.client().song_count(), Ok(None));
}
