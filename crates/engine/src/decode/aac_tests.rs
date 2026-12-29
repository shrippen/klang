//! AAC beyond what symphonia reads. The fixtures in `testdata` are 1 s made with
//! GStreamer's `fdkaacenc`: `he1.aac`, `he2.aac`, `he2.m4a` (HE-AAC v1 and v2, left white
//! noise, right 440 Hz) and `lc22.aac` (AAC-LC at 22 050 Hz, ffmpeg). `he2imp.m4a` is
//! `he2.m4a` with a header that names AAC-LC only (bytes `eb 8a 08 00` to `13 88 00 00`).

use std::io::Write as _;

use super::*;
use crate::fdk;

const CD: u32 = 44_100;
/// Frames of one access unit: SBR doubles the core's.
const SBR_FRAME: usize = 2048;

fn testdata(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name)
}

/// Whether libfdk-aac is there; says so where a test leaves early for it.
fn installed(test: &str) -> bool {
    let there = fdk::installed();
    if !there {
        // Past the test harness's capture: a skip shows.
        let _ = writeln!(std::io::stderr(), "SKIPPED {test}: no libfdk-aac.so.2");
    }
    there
}

/// The file decoded at its own rate if that is `CD`: the rate told at open, and the frames.
fn decoded(name: &str) -> (u32, Vec<f32>) {
    let mut decoder = Decoder::try_open(&testdata(name), CD, 0.0, None)
        .unwrap()
        .unwrap();
    let rate = decoder.file_rate().expect("told at open");
    let mut out = Vec::new();
    while matches!(decoder.next(&mut out).unwrap(), Step::More) {}
    (rate, out)
}

fn channel(out: &[f32], side: usize) -> Vec<f32> {
    out.iter().skip(side).step_by(2).copied().collect()
}

/// Energy of the sample-to-sample steps over that of the samples: 2 for white noise, 0.7
/// for noise that ends at 11 kHz.
fn highs(signal: &[f32]) -> f32 {
    let steps: f32 = signal
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).powi(2))
        .sum();
    steps / signal.iter().map(|sample| sample * sample).sum::<f32>()
}

/// `units`: the access units in the file.
fn assert_full(name: &str, units: usize) {
    let (rate, out) = decoded(name);
    let (left, right) = (channel(&out, 0), channel(&out, 1));

    assert_eq!(rate, CD, "{name}: rate told at open");
    assert_eq!(left.len(), units * SBR_FRAME, "{name}");
    let told = Decoder::try_open(&testdata(name), CD, 0.0, None)
        .unwrap()
        .unwrap()
        .length_s
        .expect("a file has a length");
    let heard = left.len() as f64 / f64::from(CD);
    assert!(
        (told - heard).abs() < 0.1,
        "{name}: {told} s told, {heard} s"
    );

    // The analysis reads the same frames.
    let mut frames = 0;
    each_block(&testdata(name), |block| {
        frames += block.interleaved.len() / block.channels;
        ControlFlow::Continue(())
    })
    .unwrap();
    assert_eq!(frames, units * SBR_FRAME, "{name}: in blocks");
    let highs = highs(&left);
    assert!(highs > 1.2, "{name}: {highs}, the highs are missing");
    let apart: f32 = left.iter().zip(&right).map(|(l, r)| (l - r).abs()).sum();
    let loud: f32 = left.iter().map(|l| l.abs()).sum();
    assert!(apart > 0.3 * loud, "{name}: one channel twice");
}

#[test]
fn he_aac_in_adts_has_its_highs_and_both_channels() {
    if !installed("he_aac_in_adts") {
        return;
    }
    assert_full("he1.aac", 25);
    assert_full("he2.aac", 26);
}

#[test]
fn he_aac_in_m4a_plays() {
    if !installed("he_aac_in_m4a") {
        return;
    }
    assert_full("he2.m4a", 26);
    assert_full("he2imp.m4a", 26);
}

/// Low-rate AAC-LC goes to libfdk too: the same frames, the same level, no delay.
#[test]
fn low_rate_aac_lc_sounds_as_with_symphonia() {
    if !installed("low_rate_aac_lc") {
        return;
    }
    let decode = || {
        let mut decoder = Decoder::try_open(&testdata("lc22.aac"), 22_050, 0.0, None)
            .unwrap()
            .unwrap();
        let mut out = Vec::new();
        while matches!(decoder.next(&mut out).unwrap(), Step::More) {}
        out
    };

    let (with, without) = (decode(), fdk::hidden(decode));

    assert_eq!(with.len(), without.len());
    let off = with
        .iter()
        .zip(&without)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    // libfdk gives 16 bits and rounds its own way.
    assert!(off < 4.0 / 32_768.0, "{off}");
}

#[test]
fn without_the_library_adts_plays_the_core() {
    let (rate, out) = fdk::hidden(|| decoded("he1.aac"));

    assert_eq!(rate, 22_050);
    assert!(!out.is_empty());
}

#[test]
fn without_the_library_he_aac_in_m4a_says_why() {
    let why = fdk::hidden(|| {
        Decoder::try_open(&testdata("he2.m4a"), CD, 0.0, None)
            .err()
            .expect("it cannot play")
    });

    assert!(why.contains("libfdk-aac"), "{why}");
}

/// The position meant, not one the decoder's delay off.
#[test]
fn a_seek_lands_in_he_aac() {
    if !installed("a_seek_in_he_aac") {
        return;
    }
    // Late in an access unit: the delay reaches into the next.
    let at_s = 0.5;
    for name in ["he1.aac", "he2.m4a"] {
        let mut decoder = Decoder::try_open(&testdata(name), CD, at_s, None)
            .unwrap()
            .unwrap();
        let mut out = Vec::new();
        while matches!(decoder.next(&mut out).unwrap(), Step::More) {}

        let (_, whole) = decoded(name);
        let meant = whole.len() / 2 - (at_s * f64::from(CD)) as usize;
        let off = (out.len() / 2).abs_diff(meant);
        assert!(off < 64, "{name}: {off} frames off");
    }
}

/// symphonia reads two channels at most. The fixture has a tone in the centre only.
#[test]
fn surround_aac_keeps_its_centre() {
    if !installed("surround_aac") {
        return;
    }
    let (_, out) = decoded("lc51.aac");
    let peak = |side| {
        let samples = channel(&out, side).into_iter();
        samples.fold(0.0_f32, |most, sample| most.max(sample.abs()))
    };

    assert!(peak(0) > 0.1, "{}", peak(0));
    assert!((peak(0) - peak(1)).abs() < 0.01, "{} {}", peak(0), peak(1));
}

/// The fixtures have a tone in one channel: 5.0 in the left surround, quad in the left
/// rear, 4.0 in the rear centre.
#[test]
fn surround_aac_keeps_every_side() {
    if !installed("surround_aac_sides") {
        return;
    }
    for (name, left, right) in [
        ("lc50.aac", true, false),
        ("quad.m4a", true, false),
        ("lc40.m4a", true, true),
    ] {
        let (_, out) = decoded(name);
        let peak = |side| {
            let samples = channel(&out, side).into_iter();
            samples.fold(0.0_f32, |most, sample| most.max(sample.abs()))
        };
        let there = (peak(0) > 0.05, peak(1) > 0.05);
        assert_eq!(there, (left, right), "{name}: {} {}", peak(0), peak(1));
    }
}

/// ADTS that names its channels only in the stream (configuration 0): no configuration can
/// be built from the header, and the library is not to blame.
#[test]
fn adts_without_a_channel_layout_says_so() {
    if !installed("adts_without_a_layout") {
        return;
    }
    let mut bytes = std::fs::read(testdata("lc22.aac")).unwrap();
    let mut at = 0;
    while at + 7 <= bytes.len() {
        let [a, b, c] = [3, 4, 5].map(|n| usize::from(bytes[at + n]));
        bytes[at + 2] &= !0x01;
        bytes[at + 3] &= !0xc0;
        at += (a & 3) << 11 | b << 3 | c >> 5;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pce.aac");
    std::fs::write(&path, bytes).unwrap();

    let why = Decoder::try_open(&path, CD, 0.0, None)
        .err()
        .expect("it cannot play");

    assert!(!why.contains("not installed"), "{why}");
    assert!(why.contains("channel"), "{why}");
}

/// A station that changes its format within a connection, then connects anew.
#[test]
fn another_aac_within_a_stream_does_no_harm() {
    let read = |name| std::fs::read(testdata(name)).unwrap();
    let mixed = ["he1.aac", "he2.aac", "lc22.aac", "lc51.aac", "he1.aac"].map(read);
    let stream = Stream::new();
    stream.connect("audio/aac");
    // Twice: enough stock to open before the connection is closed.
    stream.push(&mixed.concat().repeat(2));

    let claim = stream.claim();
    let open = |from| {
        let opened = Decoder::try_stream(&stream, claim, from, Dry::Report, CD).unwrap();
        let Opening::Ready(decoder) = opened else {
            panic!("not opened: {from:?}");
        };
        decoder
    };
    let decode = |mut decoder: Box<Decoder>| {
        let mut out = Vec::new();
        while matches!(decoder.next(&mut out).unwrap(), Step::More) {}
        assert!(out.iter().all(|sample| sample.is_finite()));
        out.len() as f32 / 2.0 / CD as f32
    };

    let first = open(stream::From::Start);
    stream.connect("audio/aac");
    stream.push(&read("he2.aac").repeat(3));
    stream.ended();
    let changing = decode(first);
    let anew = decode(open(stream::From::Here));

    // Some of the changing connection plays, all of the next.
    assert!(changing > 2.0, "{changing} s");
    assert!(anew > 3.0, "{anew} s");
}

/// Cut, garbled and empty access units in a station's stream: it plays on.
#[test]
fn broken_he_aac_in_a_stream_plays_on() {
    if !installed("broken_he_aac") {
        return;
    }
    let good = std::fs::read(testdata("he1.aac")).unwrap();
    let mut bad = good.clone();
    let mut at = 0;
    for unit in 0.. {
        if at + 7 > bad.len() {
            break;
        }
        let [a, b, c] = [3, 4, 5].map(|n| usize::from(bad[at + n]));
        let length = (a & 3) << 11 | b << 3 | c >> 5;
        if unit % 3 == 1 {
            bad[at + 7..at + length].fill(0xff);
        }
        at += length;
    }
    let stream = Stream::new();
    stream.connect("audio/aac");
    stream.push(&good.repeat(3));
    stream.push(&bad.repeat(3));
    stream.push(&good[..good.len() / 2]);
    stream.push(&good.repeat(3));
    stream.ended();

    let from = stream::From::Start;
    let opened = Decoder::try_stream(&stream, stream.claim(), from, Dry::Report, CD).unwrap();
    let Opening::Ready(mut decoder) = opened else {
        panic!("not opened");
    };
    assert_eq!(decoder.file_rate(), Some(CD));
    let mut out = Vec::new();
    while matches!(decoder.next(&mut out).unwrap(), Step::More) {}

    let seconds = out.len() as f32 / 2.0 / CD as f32;
    assert!(seconds > 6.0, "{seconds} s");
}

/// HE-AAC is told apart where a library without SBR (Fedora's) would halve it.
#[test]
fn he_aac_wants_sbr() {
    for (name, wants) in [
        ("he2.m4a", true),
        ("he2imp.m4a", true),
        ("he1.aac", true),
        ("he2.aac", true),
        ("lc40.m4a", false),
        ("lc50.aac", false),
    ] {
        let path = testdata(name);
        let format = open_file(&path, Default::default(), None).unwrap();
        let track = format.first_track(TrackType::Audio).unwrap();
        let params = track.codec_params.as_ref().and_then(|p| p.audio());
        assert_eq!(may_want_sbr(params.unwrap()), wants, "{name}");
    }
}

/// A library without SBR is noted at such a track.
#[test]
fn he_aac_without_sbr_is_noted() {
    if !installed("he_aac_without_sbr_is_noted") {
        return;
    }
    let path = testdata("he2.m4a");
    let play = || fdk::without_sbr(|| Decoder::try_open(&path, CD, 0.0, None).map(drop)).unwrap();
    play();
    assert!(fdk::take_missed_sbr(), "the first player hears of it");
    // A reconnect makes a new player; the next track meets the same library.
    play();
    assert!(!fdk::take_missed_sbr(), "not told again");
}

/// Without the library ADTS plays its core and nothing fails: that is missed too.
#[test]
fn he_aac_without_the_library_is_missed() {
    let misses = |name| {
        let format = open_file(&testdata(name), Default::default(), None).unwrap();
        let track = format.first_track(TrackType::Audio).unwrap();
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).unwrap();
        let own = symphonia::default::get_codecs()
            .make_audio_decoder(params, &Default::default())
            .ok();
        misses_sbr(params, own.as_deref())
    };
    let without = |name| fdk::hidden(|| misses(name));
    assert!(without("he2.aac"));
    assert!(!without("he2.m4a"), "it fails with its own reason");
    assert!(without("he2imp.m4a"), "symphonia takes it for AAC-LC");
    assert!(!without("lc40.m4a"));
    // A library without SBR halves it too.
    assert!(fdk::without_sbr(|| misses("he2imp.m4a")));
}

/// The header (none: ADTS) and the container's rate, without any file.
#[test]
fn the_header_and_the_rate_tell_sbr() {
    let cases: &[(&str, Option<&[u8]>, u32, bool)] = &[
        ("ADTS, slow", None, 22_050, true),
        ("ADTS, fast", None, 44_100, false),
        ("LC at 22 050", Some(&[0x13, 0x90]), 22_050, false),
        ("LC at 24 000", Some(&[0x13, 0x10]), 24_000, false),
        ("implicit", Some(&[0x13, 0x88]), 44_100, true),
        ("explicit", Some(&[0xeb, 0x8a, 0x08, 0x00]), 44_100, true),
        (
            "explicit, core's rate",
            Some(&[0xeb, 0x8a, 0x08, 0x00]),
            22_050,
            true,
        ),
        ("5.1 implicit", Some(&[0x13, 0x30]), 48_000, true),
        ("LC at 44 100", Some(&[0x12, 0x10]), 44_100, false),
        ("LC at 48 000", Some(&[0x11, 0x90]), 48_000, false),
        (
            "appended",
            Some(&[0x13, 0x90, 0x56, 0xe5, 0xa0]),
            22_050,
            true,
        ),
        (
            "appended, but off",
            Some(&[0x12, 0x20, 0x56, 0xe5, 0x00]),
            44_100,
            false,
        ),
        // Told from plain AAC-LC by the access units alone.
        ("implicit, core's rate", Some(&[0x13, 0x88]), 22_050, false),
        (
            "rate spelled out",
            Some(&[0x17, 0x80, 0x2b, 0x11, 0x10]),
            44_100,
            true,
        ),
        (
            "spelled out, same",
            Some(&[0x17, 0x80, 0x2b, 0x11, 0x10]),
            22_050,
            false,
        ),
        (
            "escaped object type",
            Some(&[0xf9, 0x40, 0x40]),
            96_000,
            false,
        ),
    ];
    let wrong: Vec<&str> = cases
        .iter()
        .filter(|&&(_, header, rate, wants)| {
            let mut params = AudioCodecParameters::new();
            params.sample_rate = Some(rate);
            params.extra_data = header.map(Into::into);
            may_want_sbr(&params) != wants
        })
        .map(|&(name, ..)| name)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}
