//! The master chain: every stage the person sets, in a fixed order.
//!
//! ```text
//!  stereo in ─▶ preamp ─▶ EQ ─▶ compressor ─▶ width ─▶ crossfeed ─▶ upmix ─▶ limiter ─▶ out
//!                                                                   (2 → layout channels)
//! ```

use crate::compressor::Compressor;
use crate::crossfeed::Crossfeed;
use crate::db;
use crate::eq::Eq;
use crate::layout::Layout;
use crate::limiter::Limiter;
use crate::settings::DspSettings;
use crate::upmix::{self, Upmix};
use crate::util::{Glide, glide_frames};
use crate::width::Width;

pub struct Chain {
    rate: u32,
    out: Layout,
    preamp: Glide,
    eq: Eq,
    compressor: Compressor,
    width: Width,
    crossfeed: Crossfeed,
    upmix: Option<Upmix>,
    limiter: Limiter,
}

impl Chain {
    /// A chain for `rate` that writes `out` channels. The upmix fills `out`; a layout
    /// in the settings that does not match `out` is ignored in favour of `out`.
    pub fn new(rate: u32, out: Layout, settings: &DspSettings) -> Chain {
        let upmix = match out {
            Layout::Stereo => None,
            _ => Some(Upmix::new(rate, out, &settings.upmix)),
        };
        Chain {
            rate,
            out,
            preamp: Glide::new(db(settings.preamp_db)),
            eq: Eq::new(rate, &settings.eq),
            compressor: Compressor::new(rate, &settings.compressor),
            width: Width::new(rate, settings.width),
            crossfeed: Crossfeed::new(rate, settings.crossfeed),
            upmix,
            limiter: Limiter::new(rate, out.channels(), &settings.limiter),
        }
    }

    /// Takes new settings while playing. Gains and coefficients glide, nothing clicks.
    ///
    /// Switching the upmix method restarts the upmix, which may click once.
    pub fn update(&mut self, settings: &DspSettings) {
        self.preamp
            .set(db(settings.preamp_db), glide_frames(self.rate));
        self.eq.update(&settings.eq);
        self.compressor.update(&settings.compressor);
        self.width.set(settings.width);
        self.crossfeed.set(settings.crossfeed);
        if let Some(up) = &mut self.upmix {
            up.update(&settings.upmix);
        }
        self.limiter.update(&settings.limiter);
    }

    pub fn layout(&self) -> Layout {
        self.out
    }

    /// Frames of delay the chain adds (look-ahead, FFT); the engine shifts its levels by it.
    /// Fixed for the life of the chain, whatever the settings.
    pub fn latency(&self) -> usize {
        let up = if self.upmix.is_some() {
            upmix::LATENCY
        } else {
            0
        };
        self.limiter.latency() + up
    }

    /// Processes interleaved stereo `input` into interleaved `output` of
    /// `layout().channels()` channels. `output.len() / channels == input.len() / 2`.
    /// May change `input`.
    pub fn process(&mut self, input: &mut [f32], output: &mut [f32]) {
        if !(self.preamp.settled() && self.preamp.value() == 1.0) {
            for frame in input.as_chunks_mut::<2>().0 {
                let g = self.preamp.next();
                frame[0] *= g;
                frame[1] *= g;
            }
        }
        self.eq.process(input);
        self.compressor.process(input);
        self.width.process(input);
        self.crossfeed.process(input);
        match &mut self.upmix {
            Some(up) => up.process(input, output),
            None => output.copy_from_slice(input),
        }
        self.limiter.process(output);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Band, Crossfeed as Cf, FilterKind};
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn sine(frames: usize, amp: f32) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let x = amp * (2.0 * PI * 440.0 * n as f32 / RATE as f32).sin();
                [x, 0.7 * x]
            })
            .collect()
    }

    #[test]
    fn defaults_keep_quiet_sine() {
        let mut chain = Chain::new(RATE, Layout::Stereo, &DspSettings::default());
        let input = sine(RATE as usize, 0.1);
        let mut work = input.clone();
        let mut out = vec![0.0; input.len()];
        chain.process(&mut work, &mut out);
        let d = chain.latency() * 2;
        assert_eq!(out[d..], input[..input.len() - d]);
    }

    #[test]
    fn upmix_fills_layout_with_latency() {
        let mut chain = Chain::new(RATE, Layout::Surround51, &DspSettings::default());
        assert_eq!(chain.layout(), Layout::Surround51);
        assert_eq!(
            chain.latency(),
            upmix::LATENCY + crate::limiter::lookahead(RATE)
        );
        let mut work = sine(RATE as usize, 0.1);
        let mut out = vec![0.0; RATE as usize * 6];
        chain.process(&mut work, &mut out);
        assert!(out[out.len() / 2..].iter().any(|x| x.abs() > 0.01));
    }

    #[test]
    fn hot_boost_is_limited() {
        let s = DspSettings {
            preamp_db: 12.0,
            ..DspSettings::default()
        };
        let mut chain = Chain::new(RATE, Layout::Stereo, &s);
        let mut work = sine(RATE as usize, 0.9);
        let mut out = vec![0.0; work.len()];
        chain.process(&mut work, &mut out);
        let ceiling = db(s.limiter.ceiling_db);
        assert!(out.iter().all(|x| x.abs() <= ceiling));
    }

    #[test]
    fn update_changes_sound_without_jump() {
        let mut chain = Chain::new(RATE, Layout::Stereo, &DspSettings::default());
        let mut s = DspSettings::default();
        s.eq.enabled = true;
        s.eq.bands.push(Band {
            kind: FilterKind::Peak,
            hz: 440.0,
            gain_db: 6.0,
            q: 1.0,
        });
        s.crossfeed = Cf::Medium;
        s.width = 1.5;
        s.preamp_db = -3.0;
        let first = sine(RATE as usize / 2, 0.1);
        let mut out1 = vec![0.0; first.len()];
        chain.process(&mut first.clone(), &mut out1);
        chain.update(&s);
        let mut out2 = vec![0.0; first.len()];
        chain.process(&mut sine(RATE as usize / 2, 0.1), &mut out2);
        let step = (out2[0] - out1[out1.len() - 2]).abs();
        assert!(step < 0.05, "{step}");
        assert_ne!(out1[out1.len() / 2..], out2[out2.len() / 2..]);
    }
}
