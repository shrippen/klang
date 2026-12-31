use super::*;

/// A round day start, far from the edges.
const DAY: i64 = 20_000 * 86_400;
const DAY_S: i64 = 86_400;
const LENGTH_S: u32 = 200;

fn play(song: &str, at: i64) -> Scrobbled {
    Scrobbled {
        song_id: song.to_string(),
        at,
    }
}

/// klang's log: `song` heard whole from `at` on, chosen by a radio or not.
fn logged(song: &str, at: i64, radio: bool) -> Listen {
    Listen {
        year: 2026,
        album_id: song[..1].to_string(),
        seconds: f64::from(LENGTH_S),
        song_id: Some(song.to_string()),
        artist: None,
        at: Some(at),
        radio,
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

/// The runs of the day, newest first.
fn told(server: &[Scrobbled], log: &[Listen]) -> Vec<(RunKind, Vec<String>)> {
    let days = days(server, log, &songs(), &[(DAY, DAY + DAY_S)]);
    let runs = days.into_iter().flat_map(|day| day.runs);
    runs.map(|run| (run.kind, run.songs.into_iter().map(|s| s.song.id).collect()))
        .collect()
}

/// Every play told, as `(song, time)`, oldest first.
fn heard(server: &[Scrobbled], log: &[Listen]) -> Vec<(String, i64)> {
    let days = days(server, log, &songs(), &[(DAY, DAY + DAY_S)]);
    let runs = days.into_iter().flat_map(|day| day.runs);
    let songs = runs.flat_map(|run| run.songs);
    let mut all: Vec<(String, i64)> = songs.map(|one| (one.song.id, one.at)).collect();
    all.sort_by_key(|one| one.1);
    all
}

fn names(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The list is the server's answer: also a song twice a second apart, in any order of the
/// answer (it is paged by id).
#[test]
fn every_play_of_the_server_is_told() {
    let server = [
        play("b1", DAY + 500),
        play("a1", DAY + 101),
        play("a1", DAY + 100),
    ];
    let all = [("a1", 100), ("a1", 101), ("b1", 500)];
    let all: Vec<(String, i64)> = all.map(|(id, at)| (id.to_string(), DAY + at)).to_vec();
    assert_eq!(heard(&server, &[]), all);
}

/// klang's log neither adds a play nor takes one, and does not move one.
#[test]
fn the_log_changes_neither_number_nor_order() {
    let server = [
        play("a1", DAY + 200),
        play("a1", DAY + 210),
        play("b1", DAY + 600),
    ];
    let log = [
        logged("a1", DAY, true),
        logged("a1", DAY, true),
        logged("c1", DAY + 300, true),
        logged("b1", DAY + 4000, false),
    ];
    assert_eq!(heard(&server, &log), heard(&server, &[]));
    assert_eq!(heard(&[], &log), []);
}

/// Radio is a label: the log's end of the same song at most 120 s from the server's time.
#[test]
fn a_play_is_radio_if_the_log_says_so() {
    let log = [logged("a1", DAY, true)];
    let end = DAY + i64::from(LENGTH_S);
    let kind = |song: &str, at| told(&[play(song, at)], &log)[0].0;

    for off in [-SAME_PLAY_S, 0, SAME_PLAY_S] {
        assert_eq!(kind("a1", end + off), RunKind::Radio, "off by {off}");
    }
    assert_eq!(kind("a1", end + SAME_PLAY_S + 1), RunKind::Song);
    assert_eq!(kind("a2", end), RunKind::Song, "another song");
    let chosen = [logged("a1", DAY, false)];
    assert_eq!(told(&[play("a1", end)], &chosen)[0].0, RunKind::Song);
}

#[test]
fn three_songs_of_an_album_in_a_row_are_the_album() {
    let server: Vec<Scrobbled> = ["a1", "a2", "a3", "b1", "b2", "c1"]
        .iter()
        .zip(0..)
        .map(|(id, n)| play(id, DAY + n * 300))
        .collect();

    assert_eq!(
        told(&server, &[]),
        [
            (RunKind::Song, names(&["c1"])),
            (RunKind::Song, names(&["b2"])),
            (RunKind::Song, names(&["b1"])),
            (RunKind::Album, names(&["a1", "a2", "a3"])),
        ]
    );
}

#[test]
fn radio_is_one_run_and_parts_an_album() {
    let ids = ["a1", "a2", "a3", "a4", "b1"];
    let server: Vec<Scrobbled> = ids
        .iter()
        .zip(0..)
        .map(|(id, n)| play(id, DAY + n * 300 + 200))
        .collect();
    let log = [logged("a3", DAY + 600, true), logged("a4", DAY + 900, true)];

    assert_eq!(
        told(&server, &log),
        [
            (RunKind::Song, names(&["b1"])),
            (RunKind::Radio, names(&["a3", "a4"])),
            (RunKind::Song, names(&["a2"])),
            (RunKind::Song, names(&["a1"])),
        ]
    );
}

/// The days are the caller's; one without a play is not told, a gone song neither.
#[test]
fn days_come_newest_first() {
    let server = [
        play("a1", DAY - DAY_S),
        play("b1", DAY),
        play("gone", DAY + 300),
    ];
    let spans = [
        (DAY, DAY + DAY_S),
        (DAY - 2 * DAY_S, DAY - DAY_S),
        (DAY - DAY_S, DAY),
    ];

    let days = days(&server, &[], &songs(), &spans);

    assert_eq!(
        days.iter().map(|d| d.from).collect::<Vec<_>>(),
        [DAY, DAY - DAY_S]
    );
    assert_eq!(days[0].runs.len(), 1);
}

/// One entry of the log stands for one play: the song twice in a minute, logged once, is
/// one play klang knows and one it does not.
#[test]
fn an_entry_of_the_log_stands_for_one_play() {
    let server = [
        play("a1", DAY + 1210),
        play("a1", DAY + 300),
        play("a1", DAY + 310),
        play("b1", DAY + 300),
    ];
    let log = [
        logged("a1", DAY + 100, false),
        logged("a1", DAY + 1000, false),
    ];

    let new: Vec<(&str, i64)> = unlogged(&server, &log)
        .into_iter()
        .map(|one| (one.song_id.as_str(), one.at - DAY))
        .collect();

    assert_eq!(new, [("b1", 300), ("a1", 310)]);
}
