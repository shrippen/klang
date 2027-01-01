//! Stereo frames of one rate as frames of another, in time: the first one comes out first,
//! and as many come out as the track is long.
//!
//! ```text
//!  what rubato takes:  [lead][ the track ................ ][what would follow]
//!  what rubato gives:  [delay ~7 ms, lead][ the track ........ ][rest]
//!  what goes on:                          [ the track ........ ]
//! ```
//! Delay and rest left in are heard as a gap between two tracks that belong together. Lead
//! and what follows are predicted from the track, not silent: against silence the filter
//! swings at both edges, and two files cut out of one sound jump at their seam.

use klang_dsp::predict;
use rubato::{FftFixedIn, Resampler};

/// Input frames per resampler call.
const CHUNK: usize = 1024;
/// rubato's FFT resampler splits a chunk into this many parts.
const SUB_CHUNKS: usize = 2;

pub(crate) struct Converter {
    inner: FftFixedIn<f32>,
    rate_in: u64,
    rate_out: u64,
    /// Frames of the delay and the lead still to drop.
    late: usize,
    /// The chunk taken last: what follows the track is predicted from it.
    last: [Vec<f32>; 2],
    /// Frames of the lead, once it is in front of the track; 0 before.
    lead: u64,
    /// Frames taken in, lead included, and real frames given out so far.
    fed: u64,
    made: u64,
}

impl Converter {
    pub(crate) fn new(rate_in: u32, rate_out: u32) -> Result<Converter, String> {
        let inner = FftFixedIn::new(rate_in as usize, rate_out as usize, CHUNK, SUB_CHUNKS, 2)
            .map_err(|e| e.to_string())?;
        Ok(Converter {
            late: inner.output_delay(),
            last: [Vec::new(), Vec::new()],
            inner,
            rate_in: rate_in.into(),
            rate_out: rate_out.into(),
            lead: 0,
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
        if self.lead == 0 && planes[0].len() >= CHUNK {
            self.lead_in(planes);
        }
        while planes[0].len() >= CHUNK {
            let input = [&planes[0][..CHUNK], &planes[1][..CHUNK]];
            let output = self
                .inner
                .process(&input, None)
                .map_err(|e| e.to_string())?;
            self.fed += CHUNK as u64;
            self.give(&output, u64::MAX, out);
            for (plane, last) in planes.iter_mut().zip(&mut self.last) {
                last.clear();
                last.extend(plane.drain(..CHUNK));
            }
        }
        Ok(())
    }

    /// The track is over: the rest of `planes`, and what is still inside, up to its last frame.
    pub(crate) fn finish(
        &mut self,
        planes: &mut [Vec<f32>; 2],
        out: &mut Vec<f32>,
    ) -> Result<(), String> {
        // A track shorter than a chunk: the lead fills it up.
        if self.lead == 0 {
            self.lead_in(planes);
        }
        self.take(planes, out)?;
        let real = self.fed + planes[0].len() as u64 - self.lead;
        let whole = (real * self.rate_out + self.rate_in / 2) / self.rate_in;

        while self.made < whole {
            // What would follow pushes the last frames out.
            for (plane, last) in planes.iter_mut().zip(&mut self.last) {
                let kept = plane.len();
                last.append(plane);
                let all = last.len();
                predict::extend(last, CHUNK - kept);
                plane.extend_from_slice(&last[all - kept..]);
                last.drain(..last.len() - CHUNK);
            }
            let output = self
                .inner
                .process(&planes[..], None)
                .map_err(|e| e.to_string())?;
            self.give(&output, whole, out);
            planes.iter_mut().for_each(Vec::clear);
        }
        Ok(())
    }

    /// Puts what would have come before the track in front of it, to be dropped from the
    /// output: the fewest chunk or more of input frames that are whole output frames.
    fn lead_in(&mut self, planes: &mut [Vec<f32>; 2]) {
        let unit = self.rate_in / gcd(self.rate_in, self.rate_out);
        self.lead = (CHUNK as u64).next_multiple_of(unit);
        self.late += (self.lead * self.rate_out / self.rate_in) as usize;

        for plane in planes {
            let mut backward: Vec<f32> = plane.iter().take(CHUNK).rev().copied().collect();
            let known = backward.len();
            predict::extend(&mut backward, self.lead as usize);
            plane.splice(0..0, backward.drain(known..).rev());
        }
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

fn gcd(a: u64, b: u64) -> u64 {
    match b {
        0 => a,
        _ => gcd(b, a % b),
    }
}

#[cfg(test)]
mod tests;
