//! `playbackReport`: asked for first, and never a scrobble.

use super::*;

#[test]
fn a_server_says_whether_it_takes_playback_reports() {
    let listed = r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[
        {"name":"formPost","versions":[1]},{"name":"playbackReport","versions":[1]}]}}"#;
    let fake = Fake::default().json("getOpenSubsonicExtensions", listed);
    assert_eq!(fake.client().reports_playback(), Ok(true));
    let fake = Fake::default().json("getOpenSubsonicExtensions", PING);
    assert_eq!(fake.client().reports_playback(), Ok(false));
    // A plain Subsonic server does not know the call.
    assert_eq!(Fake::default().client().reports_playback(), Ok(false));
}

/// The server must not count a play by itself: klang scrobbles.
#[test]
fn a_playback_report_carries_no_scrobble() {
    let fake = Fake::default().json("reportPlayback", PING);
    let playback = Playback {
        id: "s-1".to_string(),
        state: PlayState::Paused,
        position_s: 61.5,
        rate: 1.5,
    };
    fake.client().report_playback(&playback, "geralt").unwrap();
    for (key, value) in [
        ("mediaId", "s-1"),
        ("mediaType", "song"),
        ("positionMs", "61500"),
        ("state", "paused"),
        ("playbackRate", "1.5"),
        ("ignoreScrobble", "true"),
        ("c", "klang (geralt)"),
    ] {
        assert_eq!(fake.param(key).as_deref(), Some(value), "{key}");
    }
}
