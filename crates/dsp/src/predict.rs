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

/// Appends to `signal` the `count` samples it would go on with.
pub fn extend(signal: &mut Vec<f32>, count: usize) {
    let weights = weights(&signal[signal.len().saturating_sub(FITTED)..]);
    signal.reserve(count);
    for _ in 0..count {
        let next: f64 = weights
            .iter()
            .zip(signal.iter().rev())
            .map(|(weight, sample)| weight * f64::from(*sample))
            .sum();
        signal.push(next as f32);
    }
}

/// `weights[k]` is for the sample `k + 1` back. Burg keeps the predictor stable: what it
/// continues cannot grow without end.
fn weights(signal: &[f32]) -> Vec<f64> {
    let mut forward: Vec<f64> = signal.iter().map(|sample| f64::from(*sample)).collect();
    let mut backward = forward.clone();
    let mut weights: Vec<f64> = Vec::new();

    for order in 1..=ORDER.min(signal.len().saturating_sub(1)) {
        let (ahead, behind) = (&forward[order..], &backward[order - 1..]);
        let pairs = ahead.iter().zip(behind);
        let (dot, energy) = pairs.fold((0.0, 0.0), |(dot, energy), (f, b)| {
            (dot + f * b, energy + f * f + b * b)
        });
        // Silence, or nothing left to explain.
        if energy <= f64::MIN_POSITIVE {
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
}
