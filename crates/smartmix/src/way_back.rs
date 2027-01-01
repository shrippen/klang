//! The way back a song takes after a mix brought it to another tempo: slow enough to go
//! unheard.

use klang_dsp::WayBack;

/// The most the tempo changes from one bar to the next: 0.4 %, under what is heard of a slow
/// change. From 6 % off it takes 16 bars.
const MOST_PER_BAR: f64 = 0.004;
/// Bars over which the change sets in, and dies away.
const EASE_BARS: f64 = 1.;
/// A tempo this near its own (under a cent) needs no way back.
const THERE: f64 = 0.0005;

/// Seconds a song moved by a semitone takes back to its own pitch after the mix, and over
/// which that change sets in and dies away. Provisional until it is listened to (#359).
const PITCH_BACK_S: f64 = 20.;
const PITCH_EASE_S: f64 = 4.;

/// A song moved by `semitones` for the `mix_s` of a mix, then back to its own pitch.
pub(crate) fn pitch_back(semitones: i8, mix_s: f64) -> WayBack {
    WayBack {
        from: 2f32.powf(f32::from(semitones) / 12.),
        begin_s: mix_s,
        length_s: PITCH_BACK_S,
        ease_s: PITCH_EASE_S,
    }
}

/// The way back to 1 of a song at `from` for the `mix_s` of a mix, over bars of `bar_s` heard
/// seconds after it.
pub(crate) fn way_back(from: f64, mix_s: f64, bar_s: f64) -> Option<WayBack> {
    let off = (from - 1.).abs();
    if off < THERE {
        return None;
    }

    let bars = (off / MOST_PER_BAR + EASE_BARS).max(2. * EASE_BARS);
    Some(WayBack {
        from: from as f32,
        begin_s: mix_s,
        length_s: bars * bar_s,
        ease_s: EASE_BARS * bar_s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR_S: f64 = 2.;

    #[test]
    fn six_percent_take_sixteen_bars() {
        for from in [0.94, 1.06] {
            let back = way_back(from, 4., BAR_S).expect("a way back");
            let bars = back.length_s / BAR_S;
            assert!((15.9..16.1).contains(&bars), "{bars}");

            for bar in 0..17 {
                let t = back.begin_s + f64::from(bar) * BAR_S;
                let step = back.speed(t + BAR_S) - back.speed(t);
                assert!(step.abs() <= MOST_PER_BAR + 1e-6, "bar {bar}: {step}");
            }
        }
    }

    #[test]
    fn a_tempo_as_good_as_its_own_stays() {
        assert_eq!(way_back(1.0002, 4., BAR_S), None);
        assert!(way_back(1.002, 4., BAR_S).is_some());
    }
}
