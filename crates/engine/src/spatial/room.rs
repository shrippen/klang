//! The music as from two speakers that stand still in the room, for a head that turns: each
//! side of the flat mix is heard from its speaker, through the HRTF, wherever the head
//! looks.
//!
//! ```text
//!     L ♪        ♪ R        flat L ─▶ HRTF(direction of L seen from the head) ─┐
//!        ╲ 30° ╱                                                               ├─▶ ears
//!         (•)▲              flat R ─▶ HRTF(direction of R seen from the head) ─┘
//! ```

use audionimbus::{
    AudioBufferMut, AudioBufferRef, AudioSettings, BinauralEffect, BinauralEffectParams,
    BinauralEffectSettings, Context, Direction, Hrtf, HrtfInterpolation,
};
use klang_dsp::{Head, Position};

use super::binaural::steam;
use crate::mix::BLOCK;

/// Where the speakers stand: ±30° ahead, as stereo is mixed for.
const SPEAKERS: [Position; 2] = [
    Position {
        x: -0.5,
        y: 0.866_025_4,
        z: 0.0,
    },
    Position {
        x: 0.5,
        y: 0.866_025_4,
        z: 0.0,
    },
];
/// What makes the room as loud as the flat mix: music measured both ways
/// (`the_room_is_as_loud_as_the_flat_mix`).
const LEVEL: f32 = 0.7;
/// Seconds the way into the room and out of it takes.
const FADE_S: f32 = 0.05;

pub(super) struct Room {
    speakers: [Speaker; 2],
    /// How much of the flat mix is heard in the room: 0 none, 1 all.
    share: f32,
    /// What `share` moves by per frame.
    step: f32,
    /// One side of a block.
    side: Vec<f32>,
    /// What the ears hear of it: left, then right.
    ears: Vec<f32>,
}

struct Speaker {
    effect: BinauralEffect,
    params: BinauralEffectParams,
    place: Position,
}

impl Room {
    pub(super) fn new(
        context: &Context,
        settings: &AudioSettings,
        hrtf: &Hrtf,
    ) -> Result<Room, String> {
        let speaker = |place| {
            let hrtf = hrtf.clone();
            let made = BinauralEffectSettings { hrtf: hrtf.clone() };
            let effect = BinauralEffect::try_new(context, settings, &made)
                .map_err(|error| error.to_string())?;
            let params = BinauralEffectParams {
                direction: seen(Head::default(), place),
                interpolation: HrtfInterpolation::Bilinear,
                spatial_blend: 1.0,
                hrtf,
                peak_delays: None,
            };
            Ok::<Speaker, String>(Speaker {
                effect,
                params,
                place,
            })
        };
        let [left, right] = SPEAKERS;
        Ok(Room {
            speakers: [speaker(left)?, speaker(right)?],
            share: 0.0,
            step: 1.0 / (FADE_S * settings.sampling_rate as f32),
            side: vec![0.0; BLOCK],
            ears: vec![0.0; 2 * BLOCK],
        })
    }

    /// Moves a block of the `flat` mix to the `ears`, as `head` hears the speakers; `wanted`
    /// is the share it goes to. At 0 and wanted so, nothing is touched.
    pub(super) fn play(&mut self, wanted: f32, head: Head, flat: &mut [f32], ears: &mut [f32]) {
        if self.share == 0.0 && wanted == 0.0 {
            return;
        }
        if self.share == 0.0 {
            // What they last played is long over.
            self.speakers
                .iter_mut()
                .for_each(|speaker| speaker.effect.reset());
        }

        let from = self.share;
        for (channel, speaker) in self.speakers.iter_mut().enumerate() {
            let mut share = from;
            for (sample, frame) in self.side.iter_mut().zip(flat.as_chunks::<2>().0) {
                share = toward(share, wanted, self.step);
                *sample = frame[channel] * share * LEVEL;
            }
            self.share = share;
            if speaker.play(head, &self.side, &mut self.ears).is_none() {
                continue;
            }
            let (left, right) = self.ears.split_at(BLOCK);
            for ((ear, l), r) in ears.as_chunks_mut::<2>().0.iter_mut().zip(left).zip(right) {
                ear[0] += l;
                ear[1] += r;
            }
        }

        let mut share = from;
        for frame in flat.as_chunks_mut::<2>().0 {
            share = toward(share, wanted, self.step);
            frame[0] *= 1.0 - share;
            frame[1] *= 1.0 - share;
        }
    }
}

impl Speaker {
    /// What the ears hear of `side` into `ears`; none if Steam Audio fails.
    fn play(&mut self, head: Head, side: &[f32], ears: &mut [f32]) -> Option<()> {
        self.params.direction = seen(head, self.place);
        let input = AudioBufferRef::try_new(side, 1).ok()?;
        let mut output = AudioBufferMut::try_new(ears, 2).ok()?;
        self.effect
            .apply(&self.params, &input, &mut output)
            .ok()
            .map(|_| ())
    }
}

fn seen(head: Head, place: Position) -> Direction {
    let [x, y, z] = steam(head.hears(place));
    Direction::new(x, y, z)
}

fn toward(value: f32, target: f32, step: f32) -> f32 {
    match value < target {
        true => (value + step).min(target),
        false => (value - step).max(target),
    }
}
