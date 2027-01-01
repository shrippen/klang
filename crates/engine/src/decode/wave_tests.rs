//! WAV files of more than two channels, with and without a channel mask, one channel loud
//! at a time.

use super::*;

const RATE: u32 = 48_000;
const FRAMES: u32 = 4_800;
const LOUD: i16 = 16_000;
const PCM: u16 = 1;
const EXTENSIBLE: u16 = 0xfffe;
/// `KSDATAFORMAT_SUBTYPE_PCM`.
const SUBTYPE_PCM: [u8; 16] = [
    1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71,
];

/// 16-bit WAV of `channels`, only `loud` of them not silent; `mask` makes it extensible.
fn wav(channels: u16, loud: u16, mask: Option<u32>) -> Vec<u8> {
    let align = channels * 2;
    let data = FRAMES * u32::from(align);
    let mut fmt = Vec::new();
    fmt.extend(mask.map_or(PCM, |_| EXTENSIBLE).to_le_bytes());
    fmt.extend(channels.to_le_bytes());
    fmt.extend(RATE.to_le_bytes());
    fmt.extend((RATE * u32::from(align)).to_le_bytes());
    fmt.extend(align.to_le_bytes());
    fmt.extend(16u16.to_le_bytes());
    if let Some(mask) = mask {
        fmt.extend(22u16.to_le_bytes());
        fmt.extend(16u16.to_le_bytes());
        fmt.extend(mask.to_le_bytes());
        fmt.extend(SUBTYPE_PCM);
    }

    let mut bytes = b"RIFF".to_vec();
    bytes.extend((20 + fmt.len() as u32 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend((fmt.len() as u32).to_le_bytes());
    bytes.extend(fmt);
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    for _ in 0..FRAMES {
        for channel in 0..channels {
            let sample = if channel == loud { LOUD } else { 0 };
            bytes.extend(sample.to_le_bytes());
        }
    }
    bytes
}

/// Where each channel goes: `l`, `r`, `b`oth, `-` nowhere.
fn sides(channels: u16, mask: Option<u32>) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    (0..channels)
        .map(|loud| {
            std::fs::write(&path, wav(channels, loud, mask)).unwrap();
            let mut decoder = Decoder::try_open(&path, RATE, 0.0, None).unwrap().unwrap();
            let mut out = Vec::new();
            while matches!(decoder.next(&mut out).unwrap(), Step::More) {}
            match (out[0] > 0.0, out[1] > 0.0) {
                (true, true) => 'b',
                (true, false) => 'l',
                (false, true) => 'r',
                (false, false) => '-',
            }
        })
        .collect()
}

#[test]
fn without_a_mask_the_usual_layout() {
    for mask in [None, Some(0)] {
        for (channels, goes) in [
            (1, "b"),
            (2, "lr"),
            (3, "lrb"),
            (4, "lrlr"),
            (5, "lrblr"),
            (6, "lrb-lr"),
            (7, "lrb-lrb"),
            (8, "lrb-lrlr"),
        ] {
            assert_eq!(sides(channels, mask), goes, "{channels} channels, {mask:?}");
        }
    }
}

#[test]
fn a_mask_is_followed() {
    for (channels, mask, goes) in [
        // 3.1: L R C LFE, what a header without a mask was taken for.
        (4, 0x0f, "lrb-"),
        // 4.0: L R C back centre.
        (4, 0x107, "lrbb"),
        // Quad.
        (4, 0x33, "lrlr"),
        // 5.1 with side speakers.
        (6, 0x60f, "lrb-lr"),
    ] {
        assert_eq!(sides(channels, Some(mask)), goes, "{mask:#x}");
    }
}

const FLOAT: u16 = 3;
/// Over full scale, as a float mix may be: kept as it is.
const HOT: f32 = 3.5;

/// A mono 32-bit float WAV of `samples` at `rate`.
fn float_wav(rate: u32, samples: &[f32]) -> Vec<u8> {
    let data = samples.len() as u32 * 4;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(FLOAT.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 4).to_le_bytes());
    bytes.extend(4u16.to_le_bytes());
    bytes.extend(32u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    bytes
}

/// A tone with, here and there, what no sound is.
fn broken() -> Vec<f32> {
    let mut samples: Vec<f32> = (0..FRAMES).map(|n| (n as f32 * 0.05).sin() * 0.5).collect();
    let odd = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e37,
        -1e37,
        HOT,
        -HOT,
    ];
    for (at, value) in odd.into_iter().enumerate() {
        samples[100 + at * 500] = value;
    }
    samples
}

/// The left side of `path` as decoded for `rate`.
fn left(path: &Path, rate: u32) -> Vec<f32> {
    let mut decoder = Decoder::try_open(path, rate, 0.0, None).unwrap().unwrap();
    let mut out = Vec::new();
    while matches!(decoder.next(&mut out).unwrap(), Step::More) {}
    out.into_iter().step_by(2).collect()
}

#[test]
fn a_float_file_of_no_numbers_plays() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    let samples = broken();
    std::fs::write(&path, float_wav(44_100, &samples)).unwrap();

    // Converted: the resampler panics on what is no number.
    let converted = left(&path, RATE);
    let loudest = converted.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(
        converted.iter().all(|sample| sample.is_finite()),
        "no number"
    );
    assert!(loudest <= 100.0, "as loud as {loudest}");

    // As it is: sound stays bit for bit, over full scale too; the rest is tamed.
    let same = left(&path, 44_100);
    assert_eq!(same.len(), samples.len());
    for (at, (got, was)) in same.iter().zip(&samples).enumerate() {
        match was {
            was if !was.is_finite() => assert_eq!(*got, 0.0, "frame {at}"),
            was if was.abs() > 100.0 => assert!(got.abs() < 100.0, "frame {at}: {got}"),
            was => assert_eq!(got.to_bits(), was.to_bits(), "frame {at}"),
        }
    }
}

/// Beat analysis and waveform read the file another way.
#[test]
fn a_float_file_of_no_numbers_is_analysed_as_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    std::fs::write(&path, float_wav(RATE, &broken())).unwrap();

    let mut tamed = true;
    each_block(&path, |block| {
        tamed &= block.interleaved.iter().all(|sample| sample.abs() < 100.0);
        std::ops::ControlFlow::Continue(())
    })
    .unwrap();
    assert!(tamed, "no number, or one beyond all sound");
}
