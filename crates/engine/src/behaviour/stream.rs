//! A source without end, fed by hand as a station would be. The fixtures in `testdata`
//! are 3 s tones made with ffmpeg: `a.*` at 440 Hz, `b.*` at 660 Hz.

use std::time::{Duration, Instant};

use super::*;
use crate::deck::Deck;
use crate::{STREAM_LOST, Stream};

const WAV: &str = "audio/wav";
const MP3: &str = "audio/mpeg";
const AAC: &str = "audio/aac";
const OGG: &str = "application/ogg";

fn fixture(name: &str) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
    std::fs::read(dir.join(name)).unwrap()
}

/// A WAV tone of `seconds` as bytes, 192 kB per second.
fn wav(seconds: u32, hz: f32) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::read(tone_at(dir.path(), "w", seconds, hz)).unwrap()
}

fn live(stream: &Stream) -> Track {
    Track {
        stream: Some(stream.clone()),
        ..track(Path::new(""), "s")
    }
}

fn playing(stream: &Stream) -> Engine {
    let engine = engine();
    solo(&engine, live(stream));
    engine
}

/// Both pitches, `a` before `b`, out of one source that neither ends nor starts anew.
fn a_then_b(engine: &Engine, out: &[f32]) {
    let a = onset(out, A_HZ, 0).expect("the first stream");
    let b = onset(out, B_HZ, 0).expect("the second stream");
    assert!(a < b, "the second stream came first");
    let seen = events(engine);
    assert_eq!(seen, vec![Event::Started { id: "s".into() }]);
}

#[test]
fn a_stream_waits_for_stock_then_plays() {
    let bytes = wav(2, A_HZ);
    let stream = Stream::new();
    stream.connect(WAV);
    stream.push(&bytes[..20_000]);
    let engine = playing(&stream);

    let dry = render(&engine, 0.5);
    let waited = engine.status().waiting;
    stream.push(&bytes[20_000..]);
    let out = render(&engine, 0.5);

    assert!(waited, "not told to wait");
    assert!(peak(&dry, 0, frames(0.5)) < 1e-6, "sound below the stock");
    assert!(at(&out, A_HZ, 0.3) > THERE, "silence with stock");
    assert!(!engine.status().waiting, "still waiting while playing");
}

#[test]
fn an_empty_stream_waits_and_goes_on_only_with_new_stock() {
    let bytes = wav(6, A_HZ);
    let stream = Stream::new();
    stream.connect(WAV);
    stream.push(&bytes[..200_000]);
    let engine = playing(&stream);

    let _ = render(&engine, 2.0);
    let dry = render(&engine, 1.0);
    let starved = engine.status().waiting;
    stream.push(&bytes[200_000..210_000]);
    let trickle = render(&engine, 1.0);
    stream.push(&bytes[210_000..600_000]);
    let out = render(&engine, 1.0);

    assert!(peak(&dry, 0, frames(1.0)) < 1e-6, "sound from nothing");
    assert!(starved, "not told to wait");
    assert!(
        peak(&trickle, 0, frames(1.0)) < 1e-6,
        "went on without stock"
    );
    assert!(at(&out, A_HZ, 0.5) > THERE, "silence after new stock");
    assert!(
        events(&engine)
            .iter()
            .all(|e| matches!(e, Event::Started { .. }))
    );
}

#[test]
fn an_ended_stream_plays_out_and_ends() {
    let stream = Stream::new();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    stream.ended();
    let engine = playing(&stream);

    let out = render(&engine, 5.0);

    assert!(at(&out, A_HZ, 2.0) > THERE, "the tone is missing");
    let seen = events(&engine);
    assert!(seen.contains(&Event::Ended { id: "s".into() }), "{seen:?}");
    assert!(failures(&engine).is_empty());
}

#[test]
fn a_failed_stream_fails_with_its_text() {
    let stream = Stream::new();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    let engine = playing(&stream);

    let _ = render(&engine, 0.2);
    stream.failed("station gone");
    let _ = render(&engine, 0.2);

    assert_eq!(failures(&engine), vec!["station gone".to_string()]);
}

#[test]
fn bytes_that_are_no_audio_fail_the_stream() {
    let stream = Stream::new();
    stream.connect(MP3);
    let engine = playing(&stream);

    let mut told = Vec::new();
    for _ in 0..80 {
        stream.push(&[0u8; 16 * 1024]);
        let _ = render(&engine, 0.05);
        told.extend(failures(&engine));
    }

    assert_eq!(told.len(), 1, "{told:?}");
}

#[test]
fn a_stream_has_no_length_and_no_seek() {
    let stream = Stream::new();
    stream.connect(WAV);
    stream.push(&wav(4, A_HZ));
    let engine = playing(&stream);

    let _ = render(&engine, 1.0);
    engine.seek(3.0);
    let _ = render(&engine, 1.0);
    let status = engine.status();

    assert_eq!(status.length_s, None);
    assert!(
        (status.position_s - 2.0).abs() < 0.1,
        "at {}",
        status.position_s
    );
    assert!(failures(&engine).is_empty());
}

/// Every format a station sends, joined in the middle of nothing: its own first byte on.
#[test]
fn every_format_plays() {
    for (name, content_type, hz) in [
        ("a.mp3", MP3, A_HZ),
        ("b.aac", AAC, B_HZ),
        ("a.ogg", OGG, A_HZ),
        ("b.opus", OGG, B_HZ),
    ] {
        let stream = Stream::new();
        stream.connect(content_type);
        stream.push(&fixture(name));
        stream.ended();
        let engine = playing(&stream);

        let out = render(&engine, 2.0);

        assert!(at(&out, hz, 1.0) > THERE, "{name} is silent");
    }
}

#[test]
fn a_new_deck_begins_at_the_newest_connection() {
    let stream = Stream::new();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    stream.connect(AAC);
    stream.push(&fixture("b.aac"));
    let engine = playing(&stream);

    let out = render(&engine, 1.0);

    assert!(at(&out, B_HZ, 0.5) > THERE, "silence");
    assert!(
        onset(&out, A_HZ, 0).is_none(),
        "the old connection was heard"
    );
}

#[test]
fn a_reconnect_keeps_the_source() {
    let stream = Stream::new();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    let engine = playing(&stream);
    let mut out = render(&engine, 0.5);

    stream.connect(AAC);
    stream.push(&fixture("b.aac"));
    out.extend(render(&engine, 6.0));

    a_then_b(&engine, &out);
}

/// Ogg starts a new logical stream with every title, without a new connection.
#[test]
fn chained_ogg_plays_on() {
    for (first, second) in [("a.ogg", "b.ogg"), ("a.opus", "b.opus")] {
        let stream = Stream::new();
        stream.connect(OGG);
        stream.push(&fixture(first));
        stream.push(&fixture(second));
        stream.ended();
        let engine = playing(&stream);

        let out = render(&engine, 7.0);

        assert!(at(&out, A_HZ, 1.0) > THERE, "{first} is silent");
        assert!(at(&out, B_HZ, 4.5) > THERE, "{second} is silent");
        assert!(failures(&engine).is_empty());
    }
}

#[test]
fn a_looping_stream_plays_once_and_ends() {
    let stream = Stream::new();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    stream.ended();
    let engine = engine();
    sing(
        &engine,
        vec![Source {
            ending: Ending::Loop,
            ..Source::new("s", live(&stream))
        }],
        0.0,
    );

    let out = render(&engine, 6.0);

    assert!(at(&out, A_HZ, 1.0) > THERE);
    assert!(peak(&out, frames(5.0), frames(0.5)) < 1e-6, "began again");
}

/// Following the song's rate, a station's is one like a song's, also when the card has to
/// wait for the station to connect. Nothing of its start is lost to the change.
#[test]
fn the_card_takes_the_stations_rate() {
    const CD: u32 = 44_100;
    let stream = Stream::new();
    stream.connect(AAC);
    let engine = engine();
    engine.card(&[CD, RATE], |_| true);
    solo(&engine, live(&stream));
    let _ = render(&engine, 3.0);

    stream.push(&fixture("b.aac"));
    stream.ended();
    let out = render(&engine, 4.0);

    let switched: Vec<u32> = engine.switched().iter().map(|(_, rate)| *rate).collect();
    assert_eq!(switched, vec![CD]);
    let loud = out.iter().step_by(2).filter(|s| s.abs() > 0.1).count();
    assert!(loud > (2.5 * f64::from(CD) / 2.0) as usize, "{loud} frames");
}

/// In the pool a packet cut off by a slow station is waited for, not lost.
#[test]
fn a_stream_arriving_in_pieces_plays_whole() {
    const SECONDS: usize = 6;
    let mut bytes = fixture("a.opus");
    bytes.extend(fixture("b.opus"));
    let stream = Stream::new();
    stream.connect(OGG);
    let (start, rest) = bytes.split_at(40_000);
    stream.push(start);
    let mut deck = Deck::open(live(&stream), RATE, 0.0);
    for piece in rest.chunks(700) {
        std::thread::sleep(Duration::from_millis(2));
        stream.push(piece);
    }
    stream.ended();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut out = vec![0.0; 2 * 512];
    let mut heard = 0;
    while !deck.finished() && Instant::now() < deadline {
        heard += deck.read(1.0, &mut out);
        std::thread::sleep(Duration::from_millis(1));
    }

    assert_eq!(deck.failure(), None);
    let whole = SECONDS * RATE as usize;
    assert!(heard.abs_diff(whole) < RATE as usize / 10, "{heard} frames");
}

/// Reads `decks` until `done` or the time is up; the frames each gave.
fn read_until(
    decks: &mut [&mut Deck],
    done: impl Fn(&[&mut Deck], &[usize]) -> bool,
) -> Vec<usize> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut out = vec![0.0; 2 * 512];
    let mut heard = vec![0; decks.len()];
    while !done(decks, &heard) && Instant::now() < deadline {
        for (deck, heard) in decks.iter_mut().zip(&mut heard) {
            *heard += deck.read(1.0, &mut out);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    heard
}

/// The Ogg file without its two header pages.
fn headless(name: &str) -> Vec<u8> {
    let bytes = fixture(name);
    let third = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, window)| window == b"OggS")
        .nth(2)
        .unwrap()
        .0;
    bytes[third..].to_vec()
}

/// A title change whose header fell out of the buffer: no page fits any more.
#[test]
fn a_lost_ogg_header_fails_the_source() {
    for (first, second) in [("a.ogg", "b.ogg"), ("a.opus", "b.opus")] {
        let stream = Stream::new();
        stream.connect(OGG);
        stream.push(&fixture(first).repeat(4));
        let mut deck = Deck::open(live(&stream), RATE, 0.0);
        read_until(&mut [&mut deck], |_, heard| heard[0] > 0);
        stream.push(&headless(second).repeat(80));

        read_until(&mut [&mut deck], |decks, _| decks[0].failure().is_some());

        assert_eq!(deck.failure().as_deref(), Some(STREAM_LOST), "{second}");
    }
}

#[test]
fn zeros_instead_of_audio_fail_the_source() {
    let stream = Stream::new();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    let mut deck = Deck::open(live(&stream), RATE, 0.0);
    read_until(&mut [&mut deck], |_, heard| heard[0] > 0);
    stream.push(&vec![0; 900 * 1024]);

    read_until(&mut [&mut deck], |decks, _| decks[0].failure().is_some());

    assert_eq!(deck.failure().as_deref(), Some(STREAM_LOST));
}

/// Streams that hang inside a packet, or send nothing, hold up no file.
#[test]
fn sick_streams_hold_up_no_file() {
    let sick = |bytes: &[u8]| {
        let stream = Stream::new();
        stream.connect(MP3);
        stream.push(bytes);
        (Deck::open(live(&stream), RATE, 0.0), stream)
    };
    let mut junk = fixture("a.mp3");
    junk.extend(vec![0; 200 * 1024]);
    let mut hung: Vec<_> = (0..crate::decoders::threads())
        .map(|_| sick(&junk))
        .collect();
    let _silent: Vec<_> = (0..crate::decoders::threads()).map(|_| sick(&[])).collect();
    // Past the audio, into the zeros.
    let past = 4 * RATE as usize;
    let mut decks: Vec<&mut Deck> = hung.iter_mut().map(|(deck, _)| deck).collect();
    let deadline = Instant::now() + Duration::from_secs(2);
    read_until(&mut decks, |_, heard| {
        heard.iter().all(|&h| h >= past) || Instant::now() > deadline
    });

    let dir = tempfile::tempdir().unwrap();
    let file = track(&tone_at(dir.path(), "a", 3, A_HZ), "f");
    let mut deck = Deck::open(file, RATE, 0.0);
    let whole = 2 * RATE as usize;
    let heard = read_until(&mut [&mut deck], |_, heard| heard[0] >= whole);

    assert!(heard[0] >= whole, "{} frames", heard[0]);
}

/// The newer deck takes the stream; the older one plays out what it has.
#[test]
fn a_second_deck_ends_the_first() {
    for (name, content_type) in [("a.mp3", MP3), ("a.ogg", OGG)] {
        let stream = Stream::new();
        stream.connect(content_type);
        stream.push(&fixture(name).repeat(4));
        let mut old = Deck::open(live(&stream), RATE, 0.0);
        read_until(&mut [&mut old], |_, heard| heard[0] > 0);
        let mut new = Deck::open(live(&stream), RATE, 0.0);
        for _ in 0..8 {
            stream.push(&fixture(name));
        }

        let second = RATE as usize;
        read_until(&mut [&mut old, &mut new], |decks, heard| {
            decks[0].finished() && heard[1] >= second
        });

        assert!(old.finished(), "{name}: the old deck goes on");
        assert_eq!(old.failure(), None, "{name}");
        assert_eq!(new.failure(), None, "{name}");
    }
}

/// Frames that are whole but none of which decodes: an AAC kind klang cannot play.
#[test]
fn packets_that_never_decode_fail_the_source() {
    const HEADER: usize = 7;
    /// Begins a program config element, which the decoder refuses.
    const REFUSED: u8 = 0xA0;
    let good = fixture("b.aac");
    let mut bad = good.clone();
    let mut at = 0;
    while at + HEADER < bad.len() {
        let [a, b, c] = [bad[at + 3], bad[at + 4], bad[at + 5]].map(usize::from);
        let length = (a & 3) << 11 | b << 3 | c >> 5;
        bad[at + HEADER..at + length].fill(REFUSED);
        at += length;
    }
    let stream = Stream::new();
    stream.connect(AAC);
    stream.push(&good);
    let mut deck = Deck::open(live(&stream), RATE, 0.0);
    read_until(&mut [&mut deck], |_, heard| heard[0] > 0);
    stream.push(&bad.repeat(30));
    stream.ended();

    read_until(&mut [&mut deck], |decks, _| {
        decks[0].finished() || decks[0].failure().is_some()
    });

    assert_eq!(deck.failure().as_deref(), Some(STREAM_LOST));
}

/// A deck opened in the middle of an Ogg title has no header and will get none.
#[test]
fn a_heard_ogg_stream_under_a_new_deck_fails_at_once() {
    for name in ["a.ogg", "c.opus"] {
        let stream = Stream::new();
        stream.connect(OGG);
        stream.push(&fixture(name).repeat(4));
        let mut old = Deck::open(live(&stream), RATE, 0.0);
        read_until(&mut [&mut old], |_, heard| heard[0] > 0);
        stream.heard();
        let mut new = Deck::open(live(&stream), RATE, 0.0);
        stream.push(&fixture(name).repeat(2));

        read_until(&mut [&mut new], |decks, _| decks[0].failure().is_some());

        assert_eq!(new.failure().as_deref(), Some(STREAM_LOST), "{name}");
    }
}

/// Following the song's rate, a station that ends without a sound still ends.
#[test]
fn a_stream_that_ends_silent_ends_while_the_card_follows() {
    const CD: u32 = 44_100;
    let dir = tempfile::tempdir().unwrap();
    let header = std::fs::read(crate::testwav::tone_rated(dir.path(), "h", 0, CD, A_HZ)).unwrap();
    for bytes in [Vec::new(), header] {
        let stream = Stream::new();
        stream.connect(WAV);
        let engine = engine();
        engine.card(&[CD, RATE], |_| true);
        solo(&engine, live(&stream));
        stream.push(&bytes);
        stream.ended();

        let _ = render(&engine, 3.0);

        let seen = events(&engine);
        assert!(
            seen.contains(&Event::Idle),
            "{} bytes: {seen:?}",
            bytes.len()
        );
        assert!(!engine.status().waiting);
    }
}

/// Where the header pages of an Ogg file end: the first page with audio.
fn head_of_ogg(file: &[u8]) -> usize {
    let mut at = 0;
    while u64::from_le_bytes(file[at + 6..at + 14].try_into().unwrap()) == 0 {
        let segments = usize::from(file[at + 26]);
        let table = &file[at + 27..at + 27 + segments];
        at += 27 + segments + table.iter().map(|&n| usize::from(n)).sum::<usize>();
    }
    at
}

/// A tape lets a decoder in at any place: MP3 and AAC as they are, Ogg behind its header
/// pages.
#[test]
fn a_stream_is_joined_in_the_middle() {
    for (name, content_type, hz) in [
        ("a.mp3", MP3, A_HZ),
        ("b.aac", AAC, B_HZ),
        ("a.ogg", OGG, A_HZ),
        ("b.opus", OGG, B_HZ),
    ] {
        let file = fixture(name);
        let stream = Stream::new();
        stream.connect(content_type);
        // An odd place, in the middle of a frame or page.
        let mut from = file.len() / 3 + 1;
        if content_type == OGG {
            let head = head_of_ogg(&file);
            stream.push(&file[..head]);
            let page = file[from..].windows(4).position(|w| w == b"OggS");
            from += page.unwrap_or(0);
        }
        stream.push(&file[from..]);
        stream.ended();
        let engine = playing(&stream);

        let out = render(&engine, 2.0);

        assert!(at(&out, hz, 0.5) > THERE, "{name} is silent");
        assert!(failures(&engine).is_empty(), "{name}");
    }
}

/// A filler that reads from a store may be a connection ahead before the deck opens.
#[test]
fn a_stream_kept_in_order_begins_with_its_first_connection() {
    let stream = Stream::new();
    stream.keep_order();
    stream.connect(MP3);
    stream.push(&fixture("a.mp3"));
    stream.connect(AAC);
    stream.push(&fixture("b.aac"));
    stream.ended();
    let engine = playing(&stream);

    let out = render(&engine, 6.0);

    let first = onset(&out, A_HZ, 0).expect("the first connection");
    let second = onset(&out, B_HZ, 0).expect("the second one");
    assert!(first < second);
}

/// What is no audio, ended, ahead of the rest.
fn junk(stream: &Stream) {
    stream.connect(MP3);
    stream.push(&[0; 500]);
}

/// A connection given up is not come back to.
#[test]
fn a_stream_kept_in_order_passes_what_does_not_open() {
    for unreadable in [1, 3] {
        let stream = Stream::new();
        stream.keep_order();
        (0..unreadable).for_each(|_| junk(&stream));
        stream.connect(MP3);
        stream.push(&fixture("a.mp3"));
        stream.ended();
        let engine = playing(&stream);

        let out = render(&engine, 6.0);

        assert!(onset(&out, A_HZ, 0).is_some(), "silent after {unreadable}");
    }
}

#[test]
fn a_stream_kept_in_order_of_nothing_readable_fails() {
    let stream = Stream::new();
    stream.keep_order();
    junk(&stream);
    junk(&stream);
    stream.ended();
    let engine = playing(&stream);

    render(&engine, 2.0);

    let failed = |event: &Event| matches!(event, Event::Failed { .. });
    assert!(engine.events().try_iter().any(|event| failed(&event)));
}
