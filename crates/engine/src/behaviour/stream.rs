//! A source without end, fed by hand as a station would be. The fixtures in `testdata`
//! are 3 s tones made with ffmpeg: `a.*` at 440 Hz, `b.*` at 660 Hz.

use std::time::{Duration, Instant};

use super::*;
use crate::Stream;
use crate::deck::Deck;

const WAV: &str = "audio/wav";
const MP3: &str = "audio/mpeg";
const AAC: &str = "audio/aac";
const OGG: &str = "application/ogg";

fn fixture(name: &str) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
    std::fs::read(dir.join(name)).unwrap()
}

/// A WAV tone of `seconds` as bytes, 192 kB per second.
fn wav(name: &str, seconds: u32, hz: f32) -> Vec<u8> {
    let dir = crate::testwav::dir(name);
    let bytes = std::fs::read(tone_at(&dir, "w", seconds, hz)).unwrap();
    let _ = std::fs::remove_dir_all(dir);
    bytes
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
    let bytes = wav("stream-stock", 2, A_HZ);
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
    let bytes = wav("stream-dry", 6, A_HZ);
    let stream = Stream::new();
    stream.connect(WAV);
    stream.push(&bytes[..200_000]);
    let engine = playing(&stream);

    let _ = render(&engine, 2.0);
    let dry = render(&engine, 1.0);
    let starved = engine.status().waiting;
    stream.push(&bytes[200_000..220_000]);
    let trickle = render(&engine, 1.0);
    stream.push(&bytes[220_000..600_000]);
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
    stream.push(&wav("stream-seek", 4, A_HZ));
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
