//! More than two channels to stereo, a sound in one channel at a time.

use symphonia::core::audio::{AsGenericAudioBufferRef, AudioBuffer, AudioMut, AudioSpec};
use symphonia::core::audio::{Channels, Position};

use super::fold::SIDE_SHARE;
use super::wave::Speakers;
use super::*;

/// What `channel` of `layout` alone gives: left and right.
fn heard(layout: Position, channel: usize) -> (f32, f32) {
    let count = layout.bits().count_ones() as usize;
    let mut buf = AudioBuffer::<f32>::new(AudioSpec::new(44_100, Channels::Positioned(layout)), 1);
    buf.render_uninit(Some(1));
    let mut frame = vec![0.0; count];
    frame[channel] = 1.0;
    buf.copy_from_slice_interleaved(&&frame[..]);
    let mut planes = [Vec::new(), Vec::new()];
    stereo_planes(
        &buf.as_generic_audio_buffer_ref(),
        Speakers::Named,
        &mut Vec::new(),
        0,
        &mut planes,
    );
    (planes[0][0], planes[1][0])
}

/// Where each channel of `layout` goes, in its order: `l`, `r`, `b`oth, `-` nowhere.
fn sides(layout: Position) -> String {
    let count = layout.bits().count_ones() as usize;
    (0..count)
        .map(|channel| match heard(layout, channel) {
            (l, r) if l > 0.0 && r > 0.0 => 'b',
            (l, _) if l > 0.0 => 'l',
            (_, r) if r > 0.0 => 'r',
            _ => '-',
        })
        .collect()
}

#[test]
fn every_channel_goes_to_its_side() {
    let front = Position::FRONT_LEFT | Position::FRONT_RIGHT;
    let centre = front | Position::FRONT_CENTER;
    let rear = Position::REAR_LEFT | Position::REAR_RIGHT;
    let side = Position::SIDE_LEFT | Position::SIDE_RIGHT;
    let back = Position::REAR_CENTER;
    let lfe = Position::LFE1;

    for (name, layout, goes) in [
        ("3.0", centre, "lrb"),
        ("quad", front | rear, "lrlr"),
        ("4.0", centre | back, "lrbb"),
        ("5.0", centre | rear, "lrblr"),
        ("5.1", centre | lfe | rear, "lrb-lr"),
        ("6.1", centre | lfe | back | side, "lrb-blr"),
        ("7.1", centre | lfe | rear | side, "lrb-lrlr"),
    ] {
        assert_eq!(sides(layout), goes, "{name}");
    }
}

/// 5.1 sounds as it did, and no layout gets louder than full scale.
#[test]
fn the_levels_of_the_fold() {
    let front = Position::FRONT_LEFT | Position::FRONT_RIGHT;
    let five = front | Position::FRONT_CENTER | Position::REAR_LEFT | Position::REAR_RIGHT;
    let norm = 1.0 / (1.0 + 2.0 * SIDE_SHARE);

    for layout in [five | Position::LFE1, five] {
        assert_eq!(heard(layout, 0), (norm, 0.0));
    }
    assert_eq!(
        heard(five | Position::LFE1, 2),
        (SIDE_SHARE * norm, SIDE_SHARE * norm)
    );
    let quad = front | Position::REAR_LEFT | Position::REAR_RIGHT;
    assert_eq!(heard(quad, 2), (SIDE_SHARE / (1.0 + SIDE_SHARE), 0.0));
}
