use std::time::Duration;

use super::*;

use crate::testwav::RATE;

#[test]
fn dropping_a_deck_never_waits_for_its_decoder() {
    // The render thread drops decks; waiting there would starve the output. A decoder
    // stuck opening a file that never opens (a named pipe) shows it: a drop that
    // waited would not come back. No clock: a loaded machine cannot make it fail.
    let dir = crate::testwav::dir("dropstuck");
    let pipe = dir.join("pipe.wav");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    let track = Track {
        id: "a".into(),
        path: pipe.clone(),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    let deck = Deck::open(track, RATE, 0.0);
    std::thread::sleep(Duration::from_millis(100));

    let (done, dropped) = crossbeam_channel::bounded(1);
    std::thread::spawn(move || {
        drop(deck);
        let _ = done.send(());
    });
    let returned = dropped.recv_timeout(Duration::from_secs(2)).is_ok();

    // Let the stuck open go: open the pipe for writing once the decoder reads it.
    // Without blocking, so a decoder that stopped before its open never holds us;
    // retried, so one that opens late is not left stuck on a pipe that is gone.
    use std::os::unix::fs::OpenOptionsExt;
    let writer = || {
        std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&pipe)
    };
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while writer().is_err() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = std::fs::remove_dir_all(dir);
    assert!(returned, "the drop waited for its decoder");
}

/// Threads of this process whose name starts with `prefix`.
fn threads_named(prefix: &str) -> usize {
    let tasks = std::fs::read_dir("/proc/self/task").unwrap();
    tasks
        .filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("comm")).ok())
        .filter(|name| name.starts_with(prefix))
        .count()
}

#[test]
fn many_decks_share_a_few_decoders_and_all_play() {
    const DECKS: usize = 64;
    let dir = crate::testwav::dir("pool");
    let path = crate::testwav::tone_at(&dir, "a", 2, 440.0);
    let track = Track {
        id: "a".into(),
        path,
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };

    let mut decks: Vec<Deck> = (0..DECKS)
        .map(|_| Deck::open(track.clone(), RATE, 0.0))
        .collect();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut out = vec![0.0; 2 * 512];
    let mut playing = 0;
    while playing < DECKS && std::time::Instant::now() < deadline {
        for deck in &mut decks {
            deck.read(1.0, &mut out);
        }
        playing = decks.iter().filter(|deck| deck.taken > 0).count();
        std::thread::sleep(Duration::from_millis(10));
    }
    let decoders = threads_named("klang-decode");
    drop(decks);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(playing, DECKS, "decks that never got a frame");
    assert!(
        decoders <= crate::decoders::threads(),
        "{decoders} decode threads"
    );
}

#[test]
fn a_file_slow_to_open_holds_up_no_other_deck() {
    const DECKS: usize = 8;
    let dir = crate::testwav::dir("slowopen");
    let tone = crate::testwav::tone_at(&dir, "a", 2, 440.0);
    // Opening a named pipe waits until someone writes: a file that never opens.
    let pipe = dir.join("pipe.wav");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    let track = |path: &std::path::Path| Track {
        id: "a".into(),
        path: path.to_path_buf(),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };

    // Every pool thread holds decks with full rings, so it idles in short sleeps;
    // what comes meanwhile arrives at once.
    let busy: Vec<Deck> = (0..crate::decoders::threads() * 4)
        .map(|_| Deck::open(track(&tone), RATE, 0.0))
        .collect();
    std::thread::sleep(Duration::from_millis(300));

    let stuck = Deck::open(track(&pipe), RATE, 0.0);
    let mut decks: Vec<Deck> = (0..DECKS)
        .map(|_| Deck::open(track(&tone), RATE, 0.0))
        .collect();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let mut out = vec![0.0; 2 * 512];
    let mut playing = 0;
    while playing < DECKS && std::time::Instant::now() < deadline {
        for deck in &mut decks {
            deck.read(1.0, &mut out);
        }
        playing = decks.iter().filter(|deck| deck.taken > 0).count();
        std::thread::sleep(Duration::from_millis(10));
    }

    // Let the stuck open go: write to the pipe once.
    drop(busy);
    drop(stuck);
    let _ = std::fs::OpenOptions::new().write(true).open(&pipe);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(
        playing, DECKS,
        "decks held up behind a file that would not open"
    );
}

fn nowhere() -> Track {
    Track {
        id: "none".into(),
        path: "none".into(),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    }
}

/// A deck that takes the place of another must not run dry at once.
#[test]
fn a_deck_is_ready_with_some_stock() {
    let (mut fill, ring) = RingBuffer::new(RATE as usize * 2);
    let shared = Arc::new(Shared::default());
    let mut deck = Deck::with(nowhere(), ring, None, shared.clone(), RATE, 0.0);
    let mut push = |frames: usize| (0..frames * 2).for_each(|_| fill.push(0.1).unwrap());

    push(100);
    assert!(!deck.ready(), "ready with 100 frames");
    push((STOCK_S * f64::from(RATE)) as usize);
    assert!(deck.ready(), "waits for more");
}

#[test]
fn a_short_rest_is_ready_once_decoded() {
    let (mut fill, ring) = RingBuffer::new(RATE as usize * 2);
    let shared = Arc::new(Shared::default());
    let mut deck = Deck::with(nowhere(), ring, None, shared.clone(), RATE, 0.0);
    (0..200).for_each(|_| fill.push(0.1).unwrap());

    shared.done.store(true, Ordering::Release);
    assert!(deck.ready());
}

#[test]
fn cubic_at_zero_is_the_current_frame() {
    let taps = [[0.1, 0.2], [0.3, 0.4], [0.5, 0.6], [0.7, 0.8]];
    assert_eq!(cubic(&taps, 0.0), [0.3, 0.4]);
}

#[test]
fn cubic_follows_a_straight_line() {
    let taps = [[0.0, 0.0], [1.0, -1.0], [2.0, -2.0], [3.0, -3.0]];
    let mid = cubic(&taps, 0.5);
    assert!((mid[0] - 1.5).abs() < 1e-6);
    assert!((mid[1] + 1.5).abs() < 1e-6);
}
