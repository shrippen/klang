//! What is heard on headphones, by Steam Audio with its default HRTF: the ambisonic bus
//! through its decoder, and the flat mix in a [`Room`]. Only this file and `room.rs` name
//! audionimbus.

use audionimbus::{
    AmbisonicsDecodeEffect, AmbisonicsDecodeEffectParams, AmbisonicsDecodeEffectSettings,
    AudioBufferMut, AudioBufferRef, AudioSettings, Context, CoordinateSystem, Hrtf, HrtfSettings,
    Rendering, SpeakerLayout, Vector3,
};
use klang_dsp::ambisonics::CHANNELS;
use klang_dsp::{Head, Position};

use super::room::Room;
use crate::mix::BLOCK;

/// The bus's order: nine channels.
const ORDER: u32 = 2;

pub(super) struct Binaural {
    effect: AmbisonicsDecodeEffect,
    params: AmbisonicsDecodeEffectParams,
    /// The bus, one channel after the other, as Steam Audio takes it.
    planar: Vec<f32>,
    /// Left, then right.
    ears: Vec<f32>,
    room: Room,
    // Last: the context outlives what was made from it.
    _context: Context,
}

impl Binaural {
    /// Loads the HRTF and the decoder; fails when Steam Audio cannot make them.
    pub(super) fn new(rate: u32) -> Result<Binaural, String> {
        let context = Context::default();
        let settings = AudioSettings {
            sampling_rate: rate,
            frame_size: BLOCK as u32,
        };
        let hrtf = Hrtf::try_new(&context, &settings, &HrtfSettings::default())
            .map_err(|error| error.to_string())?;
        let room = Room::new(&context, &settings, &hrtf)?;
        let effect = AmbisonicsDecodeEffect::try_new(
            &context,
            &settings,
            &AmbisonicsDecodeEffectSettings {
                speaker_layout: SpeakerLayout::Stereo,
                hrtf: hrtf.clone(),
                max_order: ORDER,
                rendering: Rendering::Binaural,
            },
        )
        .map_err(|error| error.to_string())?;
        let params = AmbisonicsDecodeEffectParams {
            order: ORDER,
            hrtf,
            orientation: listener(Head::default()),
        };

        Ok(Binaural {
            effect,
            params,
            planar: vec![0.0; CHANNELS * BLOCK],
            ears: vec![0.0; 2 * BLOCK],
            room,
            _context: context,
        })
    }

    /// Points are heard as by a head turned so.
    pub(super) fn turn(&mut self, head: Head) {
        self.params.orientation = listener(head);
    }

    pub(super) fn room(&mut self) -> &mut Room {
        &mut self.room
    }

    /// Adds what the ears hear of `bus` (interleaved, a block) to the stereo `ears`.
    pub(super) fn decode(&mut self, bus: &[f32], ears: &mut [f32]) {
        for (frame, channels) in bus.as_chunks::<CHANNELS>().0.iter().enumerate() {
            for (channel, sample) in channels.iter().enumerate() {
                self.planar[channel * BLOCK + frame] = *sample;
            }
        }
        let Ok(input) = AudioBufferRef::try_new(&self.planar, CHANNELS) else {
            return;
        };
        let Ok(mut output) = AudioBufferMut::try_new(&mut self.ears, 2) else {
            return;
        };
        if self
            .effect
            .apply(&self.params, &input, &mut output)
            .is_err()
        {
            return;
        }

        let (left, right) = self.ears.split_at(BLOCK);
        for ((frame, l), r) in ears.as_chunks_mut::<2>().0.iter_mut().zip(left).zip(right) {
            frame[0] += l;
            frame[1] += r;
        }
    }
}

/// A direction in Steam Audio's frame: +x right, +y up, -z ahead. Our +y (ahead) is its -z;
/// the ambisonic encoding in `klang_dsp` already speaks in this frame.
pub(super) fn steam(direction: Position) -> [f32; 3] {
    [direction.x, direction.z, -direction.y]
}

/// The listener, their head turned so.
fn listener(head: Head) -> CoordinateSystem {
    let axis = |direction| {
        let [x, y, z] = steam(direction);
        Vector3::new(x, y, z)
    };
    let [right, ahead, up] = head.axes();
    CoordinateSystem {
        right: axis(right),
        up: axis(up),
        ahead: axis(ahead),
        origin: Vector3::new(0.0, 0.0, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use audionimbus::{
        AmbisonicsEncodeEffect, AmbisonicsEncodeEffectParams, AmbisonicsEncodeEffectSettings,
        Direction,
    };
    use klang_dsp::ambisonics::encode;

    use super::*;

    /// Steam Audio's own encoding of a steady 1 from `direction` (its frame), settled.
    fn encoded(direction: [f32; 3]) -> [f32; CHANNELS] {
        const FRAMES: usize = 64;
        let context = Context::default();
        let settings = AudioSettings {
            sampling_rate: 48_000,
            frame_size: FRAMES as u32,
        };
        let max_order = AmbisonicsEncodeEffectSettings { max_order: ORDER };
        let mut effect = AmbisonicsEncodeEffect::try_new(&context, &settings, &max_order)
            .expect("Steam Audio encodes");
        let params = AmbisonicsEncodeEffectParams {
            direction: Direction::new(direction[0], direction[1], direction[2]),
            order: ORDER,
        };
        let ones = [1.0; FRAMES];
        let input = AudioBufferRef::try_new(&ones, 1).expect("a mono buffer");
        let mut out = vec![0.0; CHANNELS * FRAMES];
        for _ in 0..3 {
            let mut output = AudioBufferMut::try_new(&mut out, CHANNELS).expect("a bus");
            effect
                .apply(&params, &input, &mut output)
                .expect("it encodes");
        }
        std::array::from_fn(|channel| out[channel * FRAMES + FRAMES - 1])
    }

    /// Counts this thread's heap allocations, to show decoding a block makes none on the
    /// Rust side; what Steam Audio does inside its C library this does not see.
    struct Counting;

    thread_local! {
        static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    // SAFETY: forwards to the system allocator unchanged; only counts.
    unsafe impl std::alloc::GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
            ALLOCATIONS.with(|count| count.set(count.get() + 1));
            unsafe { std::alloc::System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
            unsafe { std::alloc::System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static COUNTING: Counting = Counting;

    #[test]
    fn decoding_a_block_allocates_nothing_in_rust() {
        let mut binaural = Binaural::new(48_000).expect("Steam Audio decodes");
        let bus = vec![0.1; CHANNELS * BLOCK];
        let mut mix = vec![0.0; 2 * BLOCK];
        let mut flat = vec![0.1; 2 * BLOCK];
        binaural.decode(&bus, &mut mix);
        binaural
            .room()
            .play(1.0, Head::default(), &mut flat, &mut mix);

        let before = ALLOCATIONS.with(std::cell::Cell::get);
        binaural.decode(&bus, &mut mix);
        binaural
            .room()
            .play(1.0, Head::default(), &mut flat, &mut mix);
        let made = ALLOCATIONS.with(std::cell::Cell::get) - before;
        assert_eq!(made, 0, "decoding a block allocated {made} times");
        assert!(mix.iter().any(|sample| *sample != 0.0), "nothing decoded");

        // The count works: a box is seen.
        let probe = std::hint::black_box(Box::new(1u8));
        assert!(ALLOCATIONS.with(std::cell::Cell::get) > before, "{probe}");
    }

    #[test]
    fn our_encoding_is_steam_audios() {
        let ours = [
            (1.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (0.5, -0.7, 0.5),
        ];
        for (x, y, z) in ours {
            let theirs = encoded(steam(Position { x, y, z }));
            let mine = encode(Position { x, y, z });
            for (a, b) in mine.iter().zip(theirs) {
                assert!(
                    (a - b).abs() < 1e-3,
                    "({x}, {y}, {z}): {mine:?} against {theirs:?}"
                );
            }
        }
    }
}
