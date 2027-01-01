//! How a signal would go on: linear prediction (Burg's method), each sample a weighted sum
//! of the ones before it. Tones go on almost exactly, noise fades, silence stays silence.
//!
//! ```text
//!  [ ........ known ........ ][ predicted ...... ]
//!            └─ weights fitted here
//! ```

/// Samples a prediction looks back.
const ORDER: usize = 32;
/// Samples at the end the weights are fitted to: 23 ms at 44.1 kHz.
const FITTED: usize = 1024;
/// What is left unexplained, as a share of the signal's energy, that is rounding and no
/// longer signal: weights fitted to it swing up.
const EXPLAINED: f64 = 1e-10;
/// How far beyond the fitted samples' peak a prediction may go: a crest can lie just past
/// what is known, and a limit at the peak itself would flatten it.
const HEADROOM: f32 = 2.0;

/// Appends to `signal` the `count` samples it would go on with, none louder than
/// `HEADROOM` times the peak of what they were fitted to.
pub fn extend(signal: &mut Vec<f32>, count: usize) {
    let fitted = &signal[signal.len().saturating_sub(FITTED)..];
    let weights = weights(fitted);
    let peak = fitted
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    let limit = peak * HEADROOM;
    signal.reserve(count);
    for _ in 0..count {
        let next: f64 = weights
            .iter()
            .zip(signal.iter().rev())
            .map(|(weight, sample)| weight * f64::from(*sample))
            .sum();
        // Fitted to a few samples it may still overshoot.
        let next = next as f32;
        signal.push(if next.is_finite() {
            next.clamp(-limit, limit)
        } else {
            0.0
        });
    }
}

/// `weights[k]` is for the sample `k + 1` back. Burg keeps the predictor stable, as far as
/// it fits signal and not rounding.
fn weights(signal: &[f32]) -> Vec<f64> {
    let mut forward: Vec<f64> = signal.iter().map(|sample| f64::from(*sample)).collect();
    let mut backward = forward.clone();
    let mut weights: Vec<f64> = Vec::new();
    let mut whole = 0.0;

    for order in 1..=ORDER.min(signal.len().saturating_sub(1)) {
        let (ahead, behind) = (&forward[order..], &backward[order - 1..]);
        let pairs = ahead.iter().zip(behind);
        let (dot, energy) = pairs.fold((0.0, 0.0), |(dot, energy), (f, b)| {
            (dot + f * b, energy + f * f + b * b)
        });
        if order == 1 {
            whole = energy;
        }
        // Silence, or nothing left to explain.
        if energy <= whole * EXPLAINED {
            break;
        }

        let reflect = 2.0 * dot / energy;
        let old = weights.clone();
        for (weight, mirrored) in weights.iter_mut().zip(old.iter().rev()) {
            *weight -= reflect * mirrored;
        }
        weights.push(reflect);

        for at in (order..signal.len()).rev() {
            let (f, b) = (forward[at], backward[at - 1]);
            forward[at] = f - reflect * b;
            backward[at] = b - reflect * f;
        }
    }
    weights
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frame: usize) -> f32 {
        (frame as f32 * 0.0576).sin() * 0.25
    }

    #[test]
    fn a_tone_goes_on() {
        let mut signal: Vec<f32> = (0..2000).map(tone).collect();
        extend(&mut signal, 200);
        let off = (2000..2200)
            .map(|frame| (signal[frame] - tone(frame)).abs())
            .fold(0.0, f32::max);
        assert!(off < 0.005, "{off} off");
    }

    #[test]
    fn silence_stays_silence() {
        // After a tone too: only what is right before counts.
        let mut signal: Vec<f32> = (0..2000).map(tone).collect();
        signal.resize(2100, 0.0);
        extend(&mut signal, 100);
        assert!(signal[2100..].iter().all(|sample| *sample == 0.0));

        let mut empty = Vec::new();
        extend(&mut empty, 4);
        assert_eq!(empty, [0.0; 4]);
    }

    /// A short cut of a slow tone over an offset: fitted all but exactly at 24 bit or f32,
    /// down to the rounding at 16 bit.
    fn short(frames: usize, hz: f32, rate: f32, steps: Option<f32>) -> Vec<f32> {
        let sample = |frame: usize| {
            let turn = std::f32::consts::TAU * hz * frame as f32 / rate;
            let value = 0.3 + 0.5 * (turn + 1.0).sin();
            steps.map_or(value, |steps| (value * steps).round() / steps)
        };
        (0..frames).map(sample).collect()
    }

    /// The peak of what `signal` goes on with, as a share of its own peak.
    fn overshoot(mut signal: Vec<f32>) -> f32 {
        let known = signal.len();
        extend(&mut signal, 1200);
        let peak = |part: &[f32]| {
            part.iter().fold(0.0f32, |peak, sample| {
                assert!(sample.is_finite(), "not a number");
                peak.max(sample.abs())
            })
        };
        peak(&signal[known..]) / peak(&signal[..known]).max(f32::MIN_POSITIVE)
    }

    #[test]
    fn a_short_signal_never_swings_up() {
        const SIXTEEN: Option<f32> = Some(32_768.0);
        let mut over = Vec::new();
        let mut check = |frames, hz, rate, steps| {
            let share = overshoot(short(frames, hz, rate, steps));
            if share > HEADROOM {
                over.push((frames, hz, rate, steps, share));
            }
        };
        check(12, 123.0, 48_000.0, None);
        check(10, 179.0, 48_000.0, SIXTEEN);
        check(10, 358.0, 96_000.0, SIXTEEN);
        for frames in 2..=60 {
            for hz in (1..2000).step_by(7) {
                for steps in [None, SIXTEEN] {
                    check(frames, hz as f32, 48_000.0, steps);
                }
            }
        }
        let (count, first) = (over.len(), over.iter().take(5).collect::<Vec<_>>());
        assert!(over.is_empty(), "{count} swing up: {first:?}");
    }
}
