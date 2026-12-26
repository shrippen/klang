//! Stereo frames of one rate as frames of another, in time: the first one comes out first,
//! and as many come out as the track is long.
//!
//! ```text
//!  what rubato gives:  [delay ~7 ms][ the track ........ ][zeros of the last chunk]
//!  what goes on:                    [ the track ........ ]
//! ```
//! Left in, both are heard as a gap between two tracks that belong together.

use rubato::{FftFixedIn, Resampler};

/// Input frames per resampler call.
const CHUNK: usize = 1024;
/// rubato's FFT resampler splits a chunk into this many parts.
const SUB_CHUNKS: usize = 2;

pub(crate) struct Converter {
    inner: FftFixedIn<f32>,
    rate_in: u64,
    rate_out: u64,
    /// Frames of the delay still to drop.
    late: usize,
    /// Real frames taken in and given out so far.
    fed: u64,
    made: u64,
}

impl Converter {
    pub(crate) fn new(rate_in: u32, rate_out: u32) -> Result<Converter, String> {
        let inner = FftFixedIn::new(rate_in as usize, rate_out as usize, CHUNK, SUB_CHUNKS, 2)
            .map_err(|e| e.to_string())?;
        Ok(Converter {
            late: inner.output_delay(),
            inner,
            rate_in: rate_in.into(),
            rate_out: rate_out.into(),
            fed: 0,
            made: 0,
        })
    }

    /// Takes the full chunks of `planes` and appends what they give, interleaved, to `out`.
    pub(crate) fn take(
        &mut self,
        planes: &mut [Vec<f32>; 2],
        out: &mut Vec<f32>,
    ) -> Result<(), String> {
        while planes[0].len() >= CHUNK {
            let input = [&planes[0][..CHUNK], &planes[1][..CHUNK]];
            let output = self
                .inner
                .process(&input, None)
                .map_err(|e| e.to_string())?;
            self.fed += CHUNK as u64;
            self.give(&output, u64::MAX, out);
            planes.iter_mut().for_each(|plane| {
                plane.drain(..CHUNK);
            });
        }
        Ok(())
    }

    /// The track is over: the rest of `planes`, and what is still inside, up to its last frame.
    pub(crate) fn finish(
        &mut self,
        planes: &mut [Vec<f32>; 2],
        out: &mut Vec<f32>,
    ) -> Result<(), String> {
        self.take(planes, out)?;
        self.fed += planes[0].len() as u64;
        let whole = (self.fed * self.rate_out + self.rate_in / 2) / self.rate_in;

        while self.made < whole {
            // Silence behind the last frames pushes them out.
            planes.iter_mut().for_each(|plane| plane.resize(CHUNK, 0.0));
            let output = self
                .inner
                .process(&planes[..], None)
                .map_err(|e| e.to_string())?;
            self.give(&output, whole, out);
            planes.iter_mut().for_each(Vec::clear);
        }
        Ok(())
    }

    /// Appends `planes` to `out`, without the delay and nothing past frame `whole`.
    fn give(&mut self, planes: &[Vec<f32>], whole: u64, out: &mut Vec<f32>) {
        let frames = planes[0].len();
        let from = self.late.min(frames);
        self.late -= from;
        let left = usize::try_from(whole - self.made).unwrap_or(usize::MAX);
        let count = (frames - from).min(left);

        for frame in from..from + count {
            out.extend([planes[0][frame], planes[1][frame]]);
        }
        self.made += count as u64;
    }
}
