//! The tape: what is held of a station, and what a reader gets from a place on it.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use super::*;

const WAV: &str = "audio/wav";
const MP3: &str = "audio/mpeg";
const OGG: &str = "application/ogg";

fn secs(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

fn small() -> Limits {
    Limits {
        span: Duration::from_secs(10),
        bytes: 100_000,
        segment: 4_000,
        memory: 8_000,
        heads: 1 << 20,
    }
}

/// A tape with one connection that got `parts` bytes of each value, a second apart; the
/// first one at once.
fn taped(dir: Option<&Path>, limits: Limits, parts: &[(u8, usize)]) -> Tape {
    let mut tape = Tape::new(dir, limits);
    tape.connect(MP3, Duration::ZERO);
    for (second, (value, count)) in parts.iter().enumerate() {
        let at = secs(second as f64) + BURST;
        tape.append(&vec![*value; *count], at);
    }
    tape
}

/// All a reader gets from `spot` on: the connections announced, and their bytes.
fn read(tape: &Tape, spot: TapeSpot) -> (Vec<String>, Vec<u8>) {
    let mut cursor = Cursor::new(spot);
    let mut buf = [0; 1024];
    let (mut kinds, mut bytes) = (Vec::new(), Vec::new());
    loop {
        match tape.play(&mut cursor, &mut buf) {
            Step::Connect { content_type, head } => {
                kinds.push(content_type);
                bytes.extend_from_slice(&head);
            }
            Step::Bytes(count) => bytes.extend_from_slice(&buf[..count]),
            Step::Wait | Step::Cut | Step::Over => return (kinds, bytes),
        }
    }
}

#[test]
fn a_reader_gets_the_connection_and_its_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let tape = taped(Some(dir.path()), small(), &[(1, 3_000), (2, 3_000)]);

    let (kinds, bytes) = read(&tape, TapeSpot::At(0.0));

    assert_eq!(kinds, [MP3]);
    assert_eq!(bytes, [vec![1; 3_000], vec![2; 3_000]].concat());
    assert_eq!(tape.held(), Some((0.0, 1.0)));
}

/// What a station sends at once as it is connected is one moment.
#[test]
fn the_burst_of_a_connection_is_one_instant() {
    let dir = tempfile::tempdir().unwrap();
    let mut tape = Tape::new(Some(dir.path()), small());
    tape.connect(MP3, secs(100.0));
    tape.append(&[1; 100], secs(100.0));
    tape.append(&[2; 100], secs(100.0) + BURST / 2);
    assert_eq!(tape.held(), Some((0.0, 0.0)));

    tape.append(&[3; 100], secs(105.0) + BURST);
    assert_eq!(tape.held(), Some((0.0, 5.0)));
    assert_eq!(read(&tape, TapeSpot::At(0.0)).1[..100], [1; 100]);
    assert_eq!(read(&tape, TapeSpot::At(5.0)).1, [3; 100]);
}

/// The time without a connection is not on the tape.
#[test]
fn a_gap_between_connections_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut tape = taped(Some(dir.path()), small(), &[(1, 100), (2, 100)]);
    tape.connect(WAV, secs(60.0));
    tape.append(&[3; 100], secs(60.0));

    assert_eq!(tape.held(), Some((0.0, 1.0)));
    let (kinds, bytes) = read(&tape, TapeSpot::At(0.0));
    assert_eq!(kinds, [MP3, WAV]);
    assert_eq!(bytes.len(), 300);
}

#[test]
fn what_is_older_than_the_span_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let parts: Vec<(u8, usize)> = (0..30).map(|n| (n, 100)).collect();
    let tape = taped(Some(dir.path()), small(), &parts);

    let (from, to) = tape.held().unwrap();

    assert_eq!((from, to), (19.0, 29.0));
    assert_eq!(read(&tape, TapeSpot::At(0.0)).1[0], 19);
}

#[test]
fn the_tape_holds_no_more_than_its_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let limits = Limits {
        bytes: 10_000,
        ..small()
    };
    let parts: Vec<(u8, usize)> = (0..8).map(|n| (n, 3_000)).collect();
    let tape = taped(Some(dir.path()), limits, &parts);

    let (_, bytes) = read(&tape, TapeSpot::At(0.0));

    assert!(bytes.len() <= 10_000, "{}", bytes.len());
    assert!(bytes.ends_with(&[7; 3_000]));
    assert!(tape.held().unwrap().0 > 0.0);
}

/// The files have no name: nothing is left behind, also after a crash.
#[test]
fn nothing_of_the_tape_is_left_in_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let tape = taped(Some(dir.path()), small(), &[(1, 9_000)]);

    let folder = dir.path().join(FOLDER);
    let mode = folder.metadata().unwrap().permissions().mode();

    assert_eq!(mode & 0o777, 0o700);
    assert_eq!(folder.read_dir().unwrap().count(), 0);
    assert_eq!(read(&tape, TapeSpot::At(0.0)).1.len(), 9_000);
}

#[test]
fn without_a_cache_the_newest_bytes_stay_and_nothing_is_held() {
    let tape = taped(None, small(), &[(1, 9_000), (2, 3_000)]);

    assert_eq!(tape.held(), None);
    let (_, bytes) = read(&tape, TapeSpot::Live);
    assert!(bytes.len() <= 8_000 && bytes.ends_with(&[2; 3_000]));
}

#[test]
fn a_disk_that_takes_no_more_leaves_the_live_sound() {
    let dir = tempfile::tempdir().unwrap();
    let mut tape = taped(Some(dir.path()), small(), &[(1, 3_000)]);
    let folder = dir.path().join(FOLDER);
    let closed = std::fs::Permissions::from_mode(0o500);
    std::fs::set_permissions(&folder, closed).unwrap();

    // The next file cannot be made.
    tape.append(&[2; 3_000], secs(5.0));

    assert_eq!(tape.held(), None);
    assert!(read(&tape, TapeSpot::Live).1.ends_with(&[2; 3_000]));
    let open = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(&folder, open).unwrap();
}

#[test]
fn live_begins_a_stock_before_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let limits = Limits {
        bytes: 1 << 20,
        ..small()
    };
    let parts = [(1, 200_000), (2, 1_000)];
    let tape = taped(Some(dir.path()), limits, &parts);

    let (_, bytes) = read(&tape, TapeSpot::Live);

    assert_eq!(bytes.len() as u64, LIVE_STOCK);
}

/// A reader knows when nothing more will ever come.
#[test]
fn a_closed_tape_is_over_at_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let mut tape = taped(Some(dir.path()), small(), &[(1, 100)]);
    let mut cursor = Cursor::new(TapeSpot::At(0.0));
    let mut buf = [0; 1024];
    tape.play(&mut cursor, &mut buf);
    assert_eq!(tape.play(&mut cursor, &mut buf), Step::Bytes(100));
    assert_eq!(tape.play(&mut cursor, &mut buf), Step::Wait);

    tape.close();

    assert_eq!(tape.play(&mut cursor, &mut buf), Step::Over);
}

#[test]
fn a_reader_of_what_comes_next_skips_what_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut tape = taped(Some(dir.path()), small(), &[(1, 100)]);
    let mut cursor = Cursor::new(TapeSpot::Next);
    let mut buf = [0; 1024];
    assert_eq!(tape.play(&mut cursor, &mut buf), Step::Wait);

    tape.connect(WAV, secs(60.0));
    tape.append(&[2; 50], secs(60.0));

    let step = tape.play(&mut cursor, &mut buf);
    assert!(matches!(step, Step::Connect { content_type, .. } if content_type == WAV));
    assert_eq!(tape.play(&mut cursor, &mut buf), Step::Bytes(50));
}

fn fixture(name: &str) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/testdata");
    std::fs::read(dir.join(name)).unwrap()
}

/// An Ogg reader that joins later gets the title's header pages, then a whole page.
#[test]
fn a_reader_joining_an_ogg_title_gets_its_header() {
    let dir = tempfile::tempdir().unwrap();
    let limits = Limits {
        bytes: 1 << 20,
        ..small()
    };
    for name in ["a.ogg", "b.opus"] {
        let file = fixture(name);
        let mut tape = Tape::new(Some(dir.path()), limits);
        tape.connect(OGG, Duration::ZERO);
        // As a network gives it: in pieces that cut pages.
        let half = file.len() / 2;
        for piece in file[..half].chunks(777) {
            tape.append(piece, Duration::ZERO);
        }
        tape.append(&file[half..], secs(3.0) + BURST);

        let (_, bytes) = read(&tape, TapeSpot::At(3.0));
        let (_, all) = read(&tape, TapeSpot::At(0.0));

        assert_eq!(all, file, "{name}");
        assert!(bytes.starts_with(b"OggS"), "{name}");
        assert_eq!(bytes[..58], file[..58], "{name}: the first page");
        assert!(bytes.len() < file.len(), "{name}");
    }
}

/// A station may send hardly anything but new titles, whose headers stay in memory: then the
/// tape holds less, and its oldest place can still be joined.
#[test]
fn headers_take_no_more_memory_than_their_share() {
    let dir = tempfile::tempdir().unwrap();
    let file = fixture("b.opus");
    let limits = Limits {
        bytes: 1 << 30,
        heads: 4_000,
        ..small()
    };
    let mut tape = Tape::new(Some(dir.path()), limits);
    tape.connect(OGG, Duration::ZERO);
    for title in 0..60 {
        tape.append(&file, secs(f64::from(title) * 0.1) + BURST);
    }

    let heads = tape.connections.iter().flat_map(|c| &c.heads);
    let size: u64 = heads.map(Head::cost).sum();
    assert!(size <= limits.heads, "{size} bytes of headers");
    assert!(tape.base > 0 && tape.base < tape.end);

    let (_, bytes) = read(&tape, TapeSpot::At(0.0));
    assert!(bytes.starts_with(b"OggS"));
    assert!(bytes.ends_with(&file[file.len() - 100..]));
}

#[test]
fn a_reader_joining_flac_or_wav_gets_its_header() {
    let dir = tempfile::tempdir().unwrap();
    // "fLaC", a stream info of 34 bytes marked as the last block.
    let mut flac = b"fLaC\x80\x00\x00\x22".to_vec();
    flac.extend([7; 34]);
    // Mono 16 bit: two bytes a frame.
    let mut wav = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\x00\x00\x00".to_vec();
    wav.extend([1, 0, 1, 0, 0x44, 0xac, 0, 0, 0x88, 0x58, 1, 0, 2, 0, 16, 0]);
    wav.extend(b"data\xff\xff\xff\xff");

    for (kind, head) in [("audio/flac", flac), (WAV, wav)] {
        let mut tape = Tape::new(Some(dir.path()), small());
        tape.connect(kind, Duration::ZERO);
        // An odd number of samples' bytes, so that a place may fall inside a frame.
        tape.append(&[head.as_slice(), &[1; 101]].concat(), Duration::ZERO);
        tape.append(&[2; 99], secs(1.0) + BURST);

        let (_, bytes) = read(&tape, TapeSpot::At(1.0));

        assert_eq!(bytes[..head.len()], head, "{kind}");
        let rest = bytes.len() - head.len();
        assert!(rest >= 98, "{kind}: {rest}");
        // FLAC finds its frames itself.
        assert!(kind != WAV || rest % 2 == 0, "in the middle of a frame");
    }
}
