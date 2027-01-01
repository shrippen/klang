//! The master chain: every stage the person sets, in a fixed order.
//!
//! ```text
//!           ╭──────────── shape ─────────────╮   ╭───────────── finish ──────────────╮
//!  stereo in ─▶ preamp ─▶ curve ─▶ EQ ─▶ width ─▶ crossfeed ─┬─▶ compressor ─▶ upmix ─▶ limiter ─▶ out
//!  ears ──────▶ preamp ─▶ curve ─▶ EQ ────────────────────────┘                (2 → layout channels)
//! ```
//! `curve` and crossfeed are for headphones (`hearing: headphones` only), `EQ` is the taste;
//! the preamp is the sum of both stages' preamps and the curve's makeup (`makeup.rs`): the
//! curve sounds as loud as none.
//! Between the two the engine may move the stereo to the ears (its virtual speakers).
//!
//! Klangzauber sits between compressor and upmix: it colours what the person's settings made.
//! The ears (binaural, on headphones) join after width and crossfeed: both would smear the
//! differences between the ears that tell where a sound is. The compressor, after them,
//! hears everything.

use crate::compressor::Compressor;
use crate::crossfeed::Crossfeed;
use crate::db;
use crate::eq::Eq;
use crate::layout::Layout;
use crate::limiter::{Limiter, Limiting};
use crate::magic::Magic;
use crate::makeup::makeup_db;
use crate::settings::{self, DspSettings};
use crate::upmix::{self, Upmix};
use crate::util::{Glide, glide_frames};
use crate::width::Width;

pub struct Chain {
    rate: u32,
    out: Layout,
    preamp: Glide,
    curve: Eq,
    ears_curve: Eq,
    eq: Eq,
    /// The same EQ for the ears: a filter is linear, so this is the EQ of the sum.
    ears_eq: Eq,
    compressor: Compressor,
    width: Width,
    crossfeed: Crossfeed,
    magic: Magic,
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
        let (variant, amount) = settings.magic.heard();
        let (curve, curve_db) = settings.curve_heard();
        Chain {
            rate,
            out,
            preamp: Glide::new(db(preamp_db(settings, curve_db, rate))),
            curve: Eq::new(rate, curve),
            ears_curve: Eq::new(rate, curve),
            eq: Eq::new(rate, &settings.eq),
            ears_eq: Eq::new(rate, &settings.eq),
            compressor: Compressor::new(rate, &settings.compressor),
            width: Width::new(rate, settings.width),
            crossfeed: Crossfeed::new(rate, settings.crossfeed_heard()),
            magic: Magic::new(rate, variant, amount),
            upmix,
            limiter: Limiter::new(rate, out.channels(), &settings.limiter),
        }
    }

    /// Takes new settings while playing. Gains and coefficients glide, nothing clicks.
    ///
    /// Switching the upmix method restarts the upmix, which may click once.
    pub fn update(&mut self, settings: &DspSettings) {
        let (curve, curve_db) = settings.curve_heard();
        let preamp = db(preamp_db(settings, curve_db, self.rate));
        self.preamp.set(preamp, glide_frames(self.rate));
        self.curve.update(curve);
        self.ears_curve.update(curve);
        self.eq.update(&settings.eq);
        self.ears_eq.update(&settings.eq);
        self.compressor.update(&settings.compressor);
        self.width.set(settings.width);
        self.crossfeed.set(settings.crossfeed_heard());
        let (variant, amount) = settings.magic.heard();
        self.magic.set(variant, amount);
        if let Some(up) = &mut self.upmix {
            up.update(&settings.upmix);
        }
        self.limiter.update(&settings.limiter);
    }

    /// Another crossfeed than the settings have, until the next `update`.
    pub fn cross(&mut self, crossfeed: settings::Crossfeed) {
        self.crossfeed.set(crossfeed);
    }

    /// Whether Klangzauber is heard: the music through it, or its tail, which sounds on
    /// while silence goes in.
    pub fn rings(&self) -> bool {
        self.magic.rings()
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

    /// The first half: interleaved stereo `input` and the interleaved stereo `ears` (as long
    /// as `input`, or empty), each through its own stages, in place.
    pub fn shape(&mut self, input: &mut [f32], ears: &mut [f32]) {
        if !(self.preamp.settled() && self.preamp.value() == 1.0) {
            let mut ears = ears.as_chunks_mut::<2>().0.iter_mut();
            for frame in input.as_chunks_mut::<2>().0 {
                let g = self.preamp.next();
                frame[0] *= g;
                frame[1] *= g;
                if let Some(ear) = ears.next() {
                    ear[0] *= g;
                    ear[1] *= g;
                }
            }
        }
        self.curve.process(input);
        self.eq.process(input);
        self.width.process(input);
        self.crossfeed.process(input);
        self.ears_curve.process(ears);
        self.ears_eq.process(ears);
    }

    /// The second half: both together into interleaved `output` of `layout().channels()`
    /// channels. `output.len() / channels == input.len() / 2`. May change `input`.
    /// Returns what the limiter did to `output`.
    pub fn finish(&mut self, input: &mut [f32], ears: &[f32], output: &mut [f32]) -> Limiting {
        for (sample, ear) in input.iter_mut().zip(ears) {
            *sample += ear;
        }
        self.compressor.process(input);
        self.magic.process(input);
        match &mut self.upmix {
            Some(up) => up.process(input, output),
            None => output.copy_from_slice(input),
        }
        self.limiter.process(output)
    }
}

/// The gain ahead of the filters: the person's preamp, the curve's and its makeup.
fn preamp_db(settings: &DspSettings, curve_db: f32, rate: u32) -> f32 {
    settings.preamp_db + curve_db + makeup_db(settings, rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Band, Crossfeed as Cf, EqSettings, FilterKind, Hearing};
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn process(chain: &mut Chain, input: &mut [f32], ears: &mut [f32], output: &mut [f32]) {
        chain.shape(input, ears);
        let _ = chain.finish(input, ears, output);
    }

    fn sine(frames: usize, amp: f32) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let x = amp * (2.0 * PI * 440.0 * n as f32 / RATE as f32).sin();
                [x, 0.7 * x]
            })
            .collect()
    }

    #[test]
    fn the_ears_skip_width_and_crossfeed() {
        let s = DspSettings {
            width: 0.0,
            crossfeed: Cf::Strong,
            ..DspSettings::default()
        };
        let mut chain = Chain::new(RATE, Layout::Stereo, &s);
        let frames = RATE as usize / 2;
        let mut flat = vec![0.0; frames * 2];
        // Binaural ears: the sound in the left ear only.
        let mut ears: Vec<f32> = sine(frames, 0.1)
            .chunks(2)
            .flat_map(|frame| [frame[0], 0.0])
            .collect();
        let mut out = vec![0.0; frames * 2];
        process(&mut chain, &mut flat, &mut ears, &mut out);

        let tail = &out[out.len() / 2..];
        let peak = |channel: usize| {
            tail.iter()
                .skip(channel)
                .step_by(2)
                .fold(0.0f32, |peak, x| peak.max(x.abs()))
        };
        assert!(peak(0) > 0.05, "the left ear is not heard: {}", peak(0));
        assert!(peak(1) < 1e-4, "the right ear hears it: {}", peak(1));
    }

    #[test]
    fn defaults_keep_quiet_sine() {
        let mut chain = Chain::new(RATE, Layout::Stereo, &DspSettings::default());
        let input = sine(RATE as usize, 0.1);
        let mut work = input.clone();
        let mut out = vec![0.0; input.len()];
        process(&mut chain, &mut work, &mut [], &mut out);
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
        process(&mut chain, &mut work, &mut [], &mut out);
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
        process(&mut chain, &mut work, &mut [], &mut out);
        let ceiling = db(s.limiter.ceiling_db);
        assert!(out.iter().all(|x| x.abs() <= ceiling));
    }

    /// A boost of the curve and one of the EQ, each with its preamp.
    fn curved(hearing: Hearing) -> DspSettings {
        let boost = Band {
            kind: FilterKind::Peak,
            hz: 440.0,
            gain_db: 6.0,
            q: 1.0,
        };
        let mut s = DspSettings {
            hearing,
            ..DspSettings::default()
        };
        s.headphone_curve.filters = EqSettings {
            enabled: true,
            bands: vec![boost],
        };
        s.headphone_curve.preamp_db = -6.0;
        s
    }

    fn heard(s: &DspSettings) -> (Vec<f32>, Vec<f32>) {
        let mut chain = Chain::new(RATE, Layout::Stereo, s);
        let input = sine(RATE as usize / 2, 0.1);
        let mut work = input.clone();
        let mut out = vec![0.0; input.len()];
        process(&mut chain, &mut work, &mut [], &mut out);
        let delay = chain.latency() * 2;
        let kept = input.len() - delay;
        (input[..kept].to_vec(), out[delay..].to_vec())
    }

    #[test]
    fn the_curve_is_heard_on_headphones_only() {
        let (input, out) = heard(&curved(Hearing::Speakers));
        assert_eq!(out, input);

        let (input, out) = heard(&curved(Hearing::Headphones));
        let tail = input.len() / 2;
        // +6 dB at 440 Hz, -6 dB preamp and the makeup: not the same samples.
        assert_ne!(out[tail..], input[tail..]);
        let peak = |buf: &[f32]| buf.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
        let wanted = db(makeup_db(&curved(Hearing::Headphones), RATE));
        assert!((peak(&out[tail..]) - wanted * peak(&input[tail..])).abs() < 0.002);

        let mut off = curved(Hearing::Headphones);
        off.headphone_curve.filters.enabled = false;
        let (input, out) = heard(&off);
        assert_eq!(out, input);
    }

    #[test]
    fn crossfeed_is_heard_on_headphones_only() {
        let mut s = DspSettings {
            crossfeed: Cf::Strong,
            ..DspSettings::default()
        };
        let (input, out) = heard(&s);
        assert_eq!(out, input);

        s.hearing = Hearing::Headphones;
        let (input, out) = heard(&s);
        assert_ne!(out, input);
    }

    /// What comes binaurally goes another way through the chain: corrected there too.
    #[test]
    fn the_curve_is_heard_on_the_ears() {
        let frames = RATE as usize / 2;
        let out = |enabled: bool| {
            let mut s = curved(Hearing::Headphones);
            s.headphone_curve.preamp_db = 0.0;
            s.headphone_curve.filters.enabled = enabled;
            let mut chain = Chain::new(RATE, Layout::Stereo, &s);
            let mut out = vec![0.0; frames * 2];
            process(
                &mut chain,
                &mut vec![0.0; frames * 2],
                &mut sine(frames, 0.1),
                &mut out,
            );
            out.iter()
                .skip(frames)
                .fold(0.0f32, |peak, x| peak.max(x.abs()))
        };

        // +6 dB at the tone, less what the curve is made up for.
        let wanted = db(6.0 + makeup_db(&curved(Hearing::Headphones), RATE) - 6.0);
        let gain = out(true) / out(false);
        assert!((gain - wanted).abs() < 0.05, "{gain}, not {wanted}");
    }

    #[test]
    fn curve_and_eq_add_up_and_stay_under_the_ceiling() {
        let mut s = curved(Hearing::Headphones);
        s.eq = s.headphone_curve.filters.clone();
        s.headphone_curve.preamp_db = 12.0;
        s.preamp_db = 6.0;
        let (_, out) = heard(&s);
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
        process(&mut chain, &mut first.clone(), &mut [], &mut out1);
        chain.update(&s);
        let mut out2 = vec![0.0; first.len()];
        process(
            &mut chain,
            &mut sine(RATE as usize / 2, 0.1),
            &mut [],
            &mut out2,
        );
        let step = (out2[0] - out1[out1.len() - 2]).abs();
        assert!(step < 0.05, "{step}");
        assert_ne!(out1[out1.len() / 2..], out2[out2.len() / 2..]);
    }
}
