use super::*;

/// A round day start, far from the edges.
const DAY: i64 = 20_000 * 86_400;
const DAY_S: i64 = 86_400;
/// Every song is this long: heard from half on it counts.
const LENGTH_S: u32 = 200;

fn listen(song: &str, at: i64, seconds: f64) -> Listen {
    Listen {
        year: 2026,
        album_id: song[..1].to_string(),
        seconds,
        song_id: Some(song.to_string()),
        artist: None,
        at: Some(at),
        radio: false,
    }
}

fn full(song: &str, at: i64) -> Listen {
    listen(song, at, f64::from(LENGTH_S))
}

fn play(song: &str, at: i64) -> Scrobbled {
    Scrobbled {
        song_id: song.to_string(),
        at,
    }
}

/// Song `a1` is of album `a`. Every song the tests name.
fn songs() -> HashMap<String, Song> {
    let song = |id: &str| Song {
        id: id.to_string(),
        album_id: id[..1].to_string(),
        duration_s: LENGTH_S,
        ..Song::default()
    };
    ["a1", "a2", "a3", "a4", "b1", "b2", "c1"]
        .into_iter()
        .map(|id| (id.to_string(), song(id)))
        .collect()
}

/// `merge` with those songs.
fn merged(log: &[Listen], server: &[Scrobbled]) -> Vec<Play> {
    merge(log, server, &songs())
}

fn told(log: &[Listen], server: &[Scrobbled]) -> Vec<(RunKind, Vec<String>)> {
    let plays = merged(log, server);
    let days = days(&plays, &songs(), &[(DAY, DAY + DAY_S)]);
    let runs = days.into_iter().flat_map(|day| day.runs);
    runs.map(|run| (run.kind, run.songs.into_iter().map(|s| s.song.id).collect()))
        .collect()
}

fn ids(plays: &[Play]) -> Vec<(&str, i64)> {
    plays.iter().map(|p| (p.song_id.as_str(), p.at)).collect()
}

#[test]
fn the_same_play_is_told_once_and_klang_wins() {
    let end = DAY + i64::from(LENGTH_S);
    for off in [-SAME_PLAY_S, 0, SAME_PLAY_S] {
        let same = merged(&[full("a1", DAY)], &[play("a1", end + off)]);
        assert_eq!(ids(&same), [("a1", DAY)], "off by {off}");
    }
    let apart = merged(&[full("a1", DAY)], &[play("a1", end + SAME_PLAY_S + 1)]);
    assert_eq!(apart.len(), 2);
    let other = merged(&[full("a1", DAY)], &[play("a2", end)]);
    assert_eq!(other.len(), 2);
}

/// A song heard twice in a row is two plays: each server play matches one entry only, the
/// nearest.
#[test]
fn plays_match_one_for_one() {
    let log = [full("a1", DAY), full("a1", DAY + 210)];
    let told = merged(&log, &[play("a1", DAY + 410), play("a1", DAY + 200)]);
    assert_eq!(told.len(), 2);

    let told = merged(
        &[full("a1", DAY)],
        &[play("a1", DAY + 190), play("a1", DAY + 230)],
    );
    assert_eq!(ids(&told), [("a1", DAY), ("a1", DAY + 230)]);
}

#[test]
fn entries_without_a_time_or_song_are_left_out() {
    let mut old = full("a1", DAY);
    old.at = None;
    let mut nameless = full("a1", DAY);
    nameless.song_id = None;
    assert!(merged(&[old, nameless], &[]).is_empty());
}

/// Skipped songs do not show, unless the server counted them (a song taken up again).
#[test]
fn a_skipped_song_is_not_told() {
    let skipped = listen("a1", DAY, 99.0);
    let heard = listen("b1", DAY + 300, 100.0);
    assert_eq!(
        told(&[skipped.clone(), heard], &[]),
        [(RunKind::Song, vec!["b1".to_string()])]
    );
    assert_eq!(
        told(&[skipped], &[play("a1", DAY + 99)]),
        [(RunKind::Song, vec!["a1".to_string()])]
    );
}

#[test]
fn three_songs_of_an_album_in_a_row_are_the_album() {
    let log: Vec<Listen> = ["a1", "a2", "a3", "b1", "b2", "c1"]
        .iter()
        .zip(0..)
        .map(|(id, n)| full(id, DAY + n * 300))
        .collect();
    let name = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();

    assert_eq!(
        told(&log, &[]),
        [
            (RunKind::Song, name(&["c1"])),
            (RunKind::Song, name(&["b2"])),
            (RunKind::Song, name(&["b1"])),
            (RunKind::Album, name(&["a1", "a2", "a3"])),
        ]
    );
}

#[test]
fn radio_is_one_run_and_parts_an_album() {
    let mut log: Vec<Listen> = ["a1", "a2", "a3", "a4", "b1"]
        .iter()
        .zip(0..)
        .map(|(id, n)| full(id, DAY + n * 300))
        .collect();
    log[2].radio = true;
    log[3].radio = true;

    let kinds: Vec<(RunKind, usize)> = told(&log, &[])
        .into_iter()
        .map(|(kind, songs)| (kind, songs.len()))
        .collect();
    assert_eq!(
        kinds,
        [
            (RunKind::Song, 1),
            (RunKind::Radio, 2),
            (RunKind::Song, 1),
            (RunKind::Song, 1),
        ]
    );
}

/// The days are the caller's; one without a play is not told, a gone song neither.
#[test]
fn days_come_newest_first() {
    let log = [
        full("a1", DAY - DAY_S),
        full("b1", DAY),
        full("c1", DAY + 300),
    ];
    let plays = merged(&log, &[]);
    let mut songs = songs();
    songs.remove("c1");
    let spans = [
        (DAY, DAY + DAY_S),
        (DAY - 2 * DAY_S, DAY - DAY_S),
        (DAY - DAY_S, DAY),
    ];

    let days = days(&plays, &songs, &spans);

    assert_eq!(
        days.iter().map(|d| d.from).collect::<Vec<_>>(),
        [DAY, DAY - DAY_S]
    );
    assert_eq!(days[0].runs.len(), 1);
}

/// klang was quit in the song's second half and took it up again: two entries, one play the
/// server counted at its end.
#[test]
fn a_song_taken_up_again_is_told_once() {
    let log = [listen("a1", DAY, 120.0), listen("a1", DAY + 600, 80.0)];
    assert_eq!(
        told(&log, &[play("a1", DAY + 680)]),
        [(RunKind::Song, vec!["a1".to_string()])]
    );
}

/// Three rounds of a song with the server's clock off: in order, each finds its own.
#[test]
fn repeated_rounds_match_in_their_order() {
    let log = [
        full("a1", DAY),
        full("a1", DAY + 200),
        full("a1", DAY + 400),
    ];
    let server = [301, 501, 701].map(|end| play("a1", DAY + end));
    assert_eq!(merged(&log, &server).len(), 3);
}

#[test]
fn a_song_heard_whole_twice_stays_two() {
    assert_eq!(
        merged(&[full("a1", DAY), full("a1", DAY + 200)], &[]).len(),
        2
    );
}
