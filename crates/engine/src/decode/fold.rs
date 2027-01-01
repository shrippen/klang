//! A decoded buffer as stereo.
//!
//! ```text
//!  front left ──────────▶ L          R ◀────────── front right
//!  side, rear left ─s───▶ L          R ◀───s─ side, rear right
//!                         L ◀─s─ centres ─s─▶ R            LFE: left out
//! ```
//! `s` is [`SIDE_SHARE`]; the sum is scaled so that it cannot exceed full scale.

use symphonia::core::audio::{ChannelLabel, Channels, GenericAudioBufferRef, Position};

use super::wave::Speakers;

pub(super) const SIDE_SHARE: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The loudest a float sample is taken for, +36 dBFS: float mixes go over full scale, none
/// this far. Beyond it is a broken file, and around 1e37 the resampler's sums overflow.
const LOUDEST: f32 = 64.0;

/// What a channel adds to (left, right).
type Gain = (f32, f32);

/// Two planes of `buf`, dropping its first `skip` frames. Mono goes to both sides.
pub(super) fn stereo_planes(
    buf: &GenericAudioBufferRef,
    speakers: Speakers,
    scratch: &mut Vec<f32>,
    skip: usize,
    planes: &mut [Vec<f32>; 2],
) {
    let channels = buf.num_planes().max(1);
    copy_tamed(buf, scratch);
    let frames = scratch.chunks_exact(channels).skip(skip);

    if channels <= 2 {
        for frame in frames {
            planes[0].push(frame[0]);
            planes[1].push(frame[channels - 1]);
        }
        return;
    }

    let places = match speakers {
        Speakers::Named => positions(buf.spec().channels()),
        Speakers::Usual => usual(channels).iter().collect(),
    };
    let gains: Vec<Gain> = places.into_iter().map(gain).collect();
    let norm = norm(&gains);
    for frame in frames {
        let (mut left, mut right) = (0.0, 0.0);
        for (sample, (to_left, to_right)) in frame.iter().zip(&gains) {
            left += sample * to_left;
            right += sample * to_right;
        }
        planes[0].push(left * norm);
        planes[1].push(right * norm);
    }
}

/// `buf` interleaved into `out`, with numbers only: what is none (NaN, infinity) is silent,
/// the rest no louder than [`LOUDEST`]. Integer samples are that by themselves.
pub(super) fn copy_tamed(buf: &GenericAudioBufferRef, out: &mut Vec<f32>) {
    out.clear();
    buf.copy_to_vec_interleaved(out);
    if !matches!(
        buf,
        GenericAudioBufferRef::F32(_) | GenericAudioBufferRef::F64(_)
    ) {
        return;
    }
    for sample in out {
        *sample = match sample.is_finite() {
            true => sample.clamp(-LOUDEST, LOUDEST),
            false => 0.0,
        };
    }
}

/// One over the most a side can sum up to: its front, and a share for each other channel.
fn norm(gains: &[Gain]) -> f32 {
    let shares = |side: fn(&Gain) -> f32| gains.iter().filter(|g| side(g) == SIDE_SHARE).count();
    let most = shares(|gain| gain.0).max(shares(|gain| gain.1));
    1.0 / (1.0 + SIDE_SHARE * most as f32)
}

fn gain(position: Position) -> Gain {
    let lfe = Position::LFE1 | Position::LFE2;
    let left = Position::REAR_LEFT
        | Position::SIDE_LEFT
        | Position::FRONT_LEFT_CENTER
        | Position::FRONT_LEFT_WIDE
        | Position::TOP_FRONT_LEFT
        | Position::TOP_SIDE_LEFT
        | Position::TOP_REAR_LEFT
        | Position::BOTTOM_FRONT_LEFT;
    let right = Position::REAR_RIGHT
        | Position::SIDE_RIGHT
        | Position::FRONT_RIGHT_CENTER
        | Position::FRONT_RIGHT_WIDE
        | Position::TOP_FRONT_RIGHT
        | Position::TOP_SIDE_RIGHT
        | Position::TOP_REAR_RIGHT
        | Position::BOTTOM_FRONT_RIGHT;

    match position {
        Position::FRONT_LEFT => (1.0, 0.0),
        Position::FRONT_RIGHT => (0.0, 1.0),
        _ if lfe.contains(position) => (0.0, 0.0),
        _ if left.contains(position) => (SIDE_SHARE, 0.0),
        _ if right.contains(position) => (0.0, SIDE_SHARE),
        _ => (SIDE_SHARE, SIDE_SHARE),
    }
}

/// Where each plane's speaker stands. Positioned planes come in the order of their bits.
fn positions(channels: &Channels) -> Vec<Position> {
    match channels {
        Channels::Positioned(mask) => mask.iter().collect(),
        Channels::Custom(labels) => labels
            .iter()
            .map(|label| match label {
                ChannelLabel::Positioned(position) => *position,
                _ => Position::FRONT_CENTER,
            })
            .collect(),
        other => usual(other.count()).iter().collect(),
    }
}

/// The usual layout of so many channels, where the file names none.
fn usual(count: usize) -> Position {
    let front = Position::FRONT_LEFT | Position::FRONT_RIGHT;
    let centre = front | Position::FRONT_CENTER;
    let rear = Position::REAR_LEFT | Position::REAR_RIGHT;
    let lfe = Position::LFE1;
    match count {
        3 => centre,
        4 => front | rear,
        5 => centre | rear,
        6 => centre | lfe | rear,
        7 => centre | lfe | rear | Position::REAR_CENTER,
        8 => centre | lfe | rear | Position::SIDE_LEFT | Position::SIDE_RIGHT,
        more => Position::from_count(more as u32).unwrap_or(front),
    }
}
