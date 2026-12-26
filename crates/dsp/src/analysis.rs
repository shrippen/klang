//! What the music sounds like right now, for haptics and for the modes' visuals.
//!
//! The haptic follower and the smart mix are tuned on these level, band and beat values,
//! so changing the logic changes how they behave.
//!
//! ```text
//!  stereo ─▶ mono ─▶ one-pole splits at 200 Hz / 2 kHz ─▶ RMS per band ─▶ onset ─▶ beat
//!                └─▶ Hann ─▶ FFT ─▶ 32 log bins ─▶ spectrum
//! ```

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

/// Bins of [`Levels::spectrum`], spaced logarithmically from 30 Hz to 16 kHz.
pub const SPECTRUM_BINS: usize = 32;

/// Frames per analysis window: about 23 ms at 44.1 kHz, about 43 windows a second.
pub const WINDOW: usize = 1024;

/// Where the low band ends and the high band starts, as the haptic follower expects.
const LOW_HZ: f32 = 200.0;
const HIGH_HZ: f32 = 2_000.0;

/// About a second of onsets, which a beat has to stand out from.
const HISTORY_SECONDS: f32 = 1.0;

/// No beat follows another closer than this: 240 beats a minute.
const BEAT_GAP_SECONDS: f32 = 0.25;

/// An onset this far above the recent average is a beat, if it is loud enough at all.
const BEAT_RATIO: f32 = 1.6;
const BEAT_FLOOR: f32 = 0.02;

/// Kicks carry a beat more often than cymbals do.
const ONSET_WEIGHTS: [f32; 3] = [1.5, 1.0, 0.5];

const SPECTRUM_MIN_HZ: f32 = 30.0;
const SPECTRUM_MAX_HZ: f32 = 16_000.0;

/// Spectrum bins show this many dB below full scale as 0.
const SPECTRUM_FLOOR_DB: f32 = -70.0;

/// Frames of [`Levels::wave`]: this window and the one before, about 43 ms at 48 kHz, more
/// than one round of the lowest bass.
pub const WAVE_FRAMES: usize = 2 * WINDOW;

/// The samples heard, left and right per frame, full scale being `i16::MAX`. A fixed size:
/// the mixer must not allocate. Also what a projectM visualizer would be fed later.
pub type Wave = [[i16; 2]; WAVE_FRAMES];

/// One analysis window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    /// RMS of both channels, 0 to about 1.
    pub level: f32,
    /// Largest absolute sample.
    pub peak: f32,
    /// RMS below about 150 Hz.
    pub low: f32,
    /// RMS from about 150 Hz to 4 kHz.
    pub mid: f32,
    /// RMS above about 4 kHz.
    pub high: f32,
    /// Rise in energy against the window before, weighted toward the bass.
    pub onset: f32,
    /// This window holds a likely beat.
    pub beat: bool,
    /// Magnitude per bin, 0 to about 1.
    pub spectrum: [f32; SPECTRUM_BINS],
    /// The last [`WAVE_FRAMES`] stereo frames, up to the window's end.
    pub wave: Wave,
    /// Frames a second of `wave`; 0 in silence that was never measured.
    pub rate: u32,
}

impl Levels {
    pub const SILENT: Levels = Levels {
        level: 0.0,
        peak: 0.0,
        low: 0.0,
        mid: 0.0,
        high: 0.0,
        onset: 0.0,
        beat: false,
        spectrum: [0.0; SPECTRUM_BINS],
        wave: [[0; 2]; WAVE_FRAMES],
        rate: 0,
    };
}

/// Cuts stereo audio into windows of [`WINDOW`] frames and measures each.
pub struct Analyzer {
    low_coef: f32,
    high_coef: f32,
    beat_gap: usize,
    rate: u32,
    mono: [f32; WINDOW],
    wave: Wave,
    fill: usize,
    below_low: f32,
    below_high: f32,
    squares: [f32; 4],
    peak: f32,
    previous: Option<[f32; 3]>,
    onsets: Vec<f32>,
    onsets_pos: usize,
    onsets_len: usize,
    since_beat: usize,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    window_sum: f32,
    fft_in: Vec<f32>,
    spec: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    bins: [(usize, usize); SPECTRUM_BINS],
}

/// A one-pole low-pass coefficient for `cutoff`.
fn one_pole(cutoff: f32, rate: f32) -> f32 {
    1.0 - (-2.0 * std::f32::consts::PI * cutoff / rate).exp()
}

/// A sample as [`Wave`] holds it.
fn quantize(x: f32) -> i16 {
    (x.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

/// FFT bin range of each log-spaced spectrum bin.
fn bin_ranges(rate: f32) -> [(usize, usize); SPECTRUM_BINS] {
    let per_bin = rate / WINDOW as f32;
    let top = WINDOW / 2;
    let ratio = (SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ).powf(1.0 / SPECTRUM_BINS as f32);
    std::array::from_fn(|i| {
        let lo = SPECTRUM_MIN_HZ * ratio.powi(i as i32);
        let first = ((lo / per_bin).round() as usize).min(top);
        let last = ((lo * ratio / per_bin).round() as usize).clamp(first, top);
        (first, last)
    })
}

impl Analyzer {
    pub fn new(rate: u32) -> Analyzer {
        let frames_a_second = rate;
        let rate = rate as f32;
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
        let window: Vec<f32> = (0..WINDOW)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / WINDOW as f32).cos())
            .collect();
        let onsets_len = ((rate * HISTORY_SECONDS / WINDOW as f32) as usize).max(1);
        Analyzer {
            low_coef: one_pole(LOW_HZ, rate),
            high_coef: one_pole(HIGH_HZ, rate),
            beat_gap: (rate * BEAT_GAP_SECONDS) as usize,
            rate: frames_a_second,
            mono: [0.0; WINDOW],
            wave: [[0; 2]; WAVE_FRAMES],
            fill: 0,
            below_low: 0.0,
            below_high: 0.0,
            squares: [0.0; 4],
            peak: 0.0,
            previous: None,
            onsets: vec![0.0; onsets_len],
            onsets_pos: 0,
            onsets_len: 0,
            since_beat: usize::MAX / 2,
            window_sum: window.iter().sum(),
            window,
            fft_in: vec![0.0; WINDOW],
            spec: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            bins: bin_ranges(rate),
        }
    }

    /// Takes interleaved stereo frames and calls `out` once for every window completed.
    pub fn feed(&mut self, stereo: &[f32], mut out: impl FnMut(Levels)) {
        for frame in stereo.as_chunks::<2>().0 {
            self.push(frame[0], frame[1]);
            if self.fill == WINDOW {
                out(self.finish());
            }
        }
    }

    /// Forgets the history, e.g. after a seek, so the next window is no false beat.
    pub fn reset(&mut self) {
        self.fill = 0;
        self.squares = [0.0; 4];
        self.peak = 0.0;
        self.wave = [[0; 2]; WAVE_FRAMES];
        self.previous = None;
        self.onsets_len = 0;
        self.onsets_pos = 0;
        self.since_beat = usize::MAX / 2;
    }

    /// Folds one frame into the window: mono, bands, peak, wave.
    fn push(&mut self, l: f32, r: f32) {
        let mono = (l + r) / 2.0;
        self.peak = self.peak.max(l.abs()).max(r.abs());
        self.below_low += self.low_coef * (mono - self.below_low);
        self.below_high += self.high_coef * (mono - self.below_high);
        let bands = [
            mono,
            self.below_low,
            self.below_high - self.below_low,
            mono - self.below_high,
        ];
        for (sum, band) in self.squares.iter_mut().zip(bands) {
            *sum += band * band;
        }
        self.mono[self.fill] = mono;
        self.wave[WINDOW + self.fill] = [quantize(l), quantize(r)];
        self.fill += 1;
    }

    /// Weighted rise of the bands against the window before.
    fn onset(&self, bands: [f32; 3]) -> f32 {
        let Some(before) = self.previous else {
            return 0.0;
        };
        (0..3)
            .map(|i| ONSET_WEIGHTS[i] * (bands[i] - before[i]).max(0.0))
            .sum()
    }

    /// Whether `onset` stands out from the recent ones; records it either way.
    fn is_beat(&mut self, onset: f32) -> bool {
        let recent = match self.onsets_len {
            0 => 0.0,
            n => self.onsets[..n].iter().sum::<f32>() / n as f32,
        };
        self.since_beat = self.since_beat.saturating_add(WINDOW);
        let beat = self.previous.is_some()
            && onset >= BEAT_FLOOR
            && onset > recent * BEAT_RATIO
            && self.since_beat >= self.beat_gap;
        if beat {
            self.since_beat = 0;
        }
        self.onsets[self.onsets_pos] = onset;
        self.onsets_pos = (self.onsets_pos + 1) % self.onsets.len();
        self.onsets_len = (self.onsets_len + 1).min(self.onsets.len());
        beat
    }

    fn finish(&mut self) -> Levels {
        let rms = |sum: f32| (sum / WINDOW as f32).sqrt().min(1.0);
        let bands = [
            rms(self.squares[1]),
            rms(self.squares[2]),
            rms(self.squares[3]),
        ];
        let onset = self.onset(bands);
        let beat = self.is_beat(onset);
        let levels = Levels {
            level: rms(self.squares[0]),
            peak: self.peak.min(1.0),
            low: bands[0],
            mid: bands[1],
            high: bands[2],
            onset,
            beat,
            spectrum: self.spectrum(),
            wave: self.wave,
            rate: self.rate,
        };
        self.wave.copy_within(WINDOW.., 0);
        self.previous = Some(bands);
        self.fill = 0;
        self.squares = [0.0; 4];
        self.peak = 0.0;
        levels
    }

    /// Log-spaced magnitudes of the window, in dB mapped to 0..1.
    fn spectrum(&mut self) -> [f32; SPECTRUM_BINS] {
        for i in 0..WINDOW {
            self.fft_in[i] = self.mono[i] * self.window[i];
        }
        let done =
            self.fft
                .process_with_scratch(&mut self.fft_in, &mut self.spec, &mut self.scratch);
        if done.is_err() {
            return [0.0; SPECTRUM_BINS];
        }
        // A sine of amplitude 1 gives a peak of window_sum / 2.
        let scale = 2.0 / self.window_sum;
        std::array::from_fn(|i| {
            let (first, last) = self.bins[i];
            let top = self.spec[first..=last]
                .iter()
                .fold(0.0_f32, |m, c| m.max(c.norm()));
            let db = 20.0 * (top * scale).log10();
            ((db - SPECTRUM_FLOOR_DB) / -SPECTRUM_FLOOR_DB).clamp(0.0, 1.0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn run(audio: &[f32]) -> Vec<Levels> {
        let mut a = Analyzer::new(RATE);
        let mut all = Vec::new();
        a.feed(audio, |l| all.push(l));
        all
    }

    fn sine(hz: f32, amp: f32, seconds: f32) -> Vec<f32> {
        (0..(RATE as f32 * seconds) as usize)
            .flat_map(|n| {
                let x = amp * (2.0 * PI * hz * n as f32 / RATE as f32).sin();
                [x, x]
            })
            .collect()
    }

    #[test]
    fn windows_come_in_whole_blocks() {
        let mut a = Analyzer::new(RATE);
        let mut count = 0;
        let audio = sine(440.0, 0.5, 0.1);
        for chunk in audio.chunks(300) {
            a.feed(chunk, |_| count += 1);
        }
        assert_eq!(count, 4800 / WINDOW);
    }

    /// This window and the one before, left and right apart: a sine left, silence right.
    #[test]
    fn the_wave_is_the_last_two_windows() {
        let left: Vec<f32> = (0..3 * WINDOW)
            .map(|n| 0.5 * (2.0 * PI * 1000.0 * n as f32 / RATE as f32).sin())
            .collect();
        let audio: Vec<f32> = left.iter().flat_map(|x| [*x, 0.0]).collect();
        let w = run(&audio)[2];
        assert_eq!(w.rate, RATE);
        for (k, [l, r]) in w.wave.iter().enumerate() {
            let expected = left[3 * WINDOW - WAVE_FRAMES + k] * f32::from(i16::MAX);
            assert!(
                (f32::from(*l) - expected).abs() <= 1.0,
                "{k}: {l} {expected}"
            );
            assert_eq!(*r, 0, "{k}");
        }
    }

    /// Beyond full scale the wave stops at it.
    #[test]
    fn the_wave_clips_at_full_scale() {
        let w = run(&[2.0, -2.0].repeat(WINDOW))[0];
        assert_eq!(w.wave[WINDOW], [i16::MAX, -i16::MAX]);
    }

    #[test]
    fn levels_of_a_sine() {
        let windows = run(&sine(600.0, 0.5, 0.5));
        let w = windows.last().unwrap();
        assert!((w.level - 0.5 / 2f32.sqrt()).abs() < 0.01, "{}", w.level);
        assert!((w.peak - 0.5).abs() < 0.01);
        assert!(w.mid > 0.8 * w.level && w.low < 0.4 * w.level);
    }

    #[test]
    fn bass_lands_in_low() {
        let w = *run(&sine(60.0, 0.5, 0.5)).last().unwrap();
        assert!(w.low > 0.8 * w.level, "{} {}", w.low, w.level);
    }

    #[test]
    fn steady_sine_has_no_beat() {
        // Whole cycles per window (440 Hz): a partial cycle would make the RMS flicker.
        let windows = run(&sine(468.75, 0.5, 4.0));
        assert!(windows.iter().all(|w| !w.beat));
    }

    #[test]
    fn click_track_at_120_bpm_beats() {
        let beat = RATE as usize / 2;
        let mut audio = vec![0.0; 2 * beat * 10];
        for k in 0..10 {
            for n in 0..240 {
                let x = 0.8 * (2.0 * PI * 100.0 * n as f32 / RATE as f32).sin();
                audio[2 * (k * beat + 4800 + n)] = x;
                audio[2 * (k * beat + 4800 + n) + 1] = x;
            }
        }
        let beats: Vec<usize> = run(&audio)
            .iter()
            .enumerate()
            .filter(|(_, w)| w.beat)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(beats.len(), 10, "{beats:?}");
        for (k, i) in beats.iter().enumerate() {
            let expected = (k * beat + 4800) / WINDOW;
            assert!(i.abs_diff(expected) <= 1, "{k}: {i} vs {expected}");
        }
    }

    #[test]
    fn reset_forgets_history() {
        let mut a = Analyzer::new(RATE);
        let mut beats = 0;
        a.feed(&sine(468.75, 0.5, 0.2), |_| ());
        a.reset();
        a.feed(&sine(468.75, 0.5, 0.2), |w| beats += usize::from(w.beat));
        assert_eq!(beats, 0);
    }

    #[test]
    fn spectrum_peaks_at_tone() {
        let w = *run(&sine(1000.0, 0.5, 0.2)).last().unwrap();
        let top = (0..SPECTRUM_BINS)
            .max_by(|a, b| w.spectrum[*a].total_cmp(&w.spectrum[*b]))
            .unwrap();
        let ratio = (SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ).powf(1.0 / SPECTRUM_BINS as f32);
        let hz = SPECTRUM_MIN_HZ * ratio.powf(top as f32 + 0.5);
        assert!((hz / 1000.0).ln().abs() < ratio.ln() * 1.5, "{hz}");
        assert!(w.spectrum[top] > 0.9);
        assert!(w.spectrum.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
