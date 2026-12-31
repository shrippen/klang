//! From the ring's `f32` (full scale ±1) to the whole numbers a card takes. Runs in the
//! audio callback: no allocation, no lock.

/// Full scale of the whole-number formats: one step more than the largest value.
const SCALE_I32: f64 = 2_147_483_648.0;
const SCALE_I24: f64 = 8_388_608.0;
const SCALE_I16: f64 = 32_768.0;
/// Any number but zero starts an xorshift.
const SEED: u32 = 0x9E37_79B9;

/// TPDF dither for 16 bits: below its steps, what is rounded away would follow the music
/// and be heard as distortion; with the noise it is a steady hiss.
pub(super) struct Dither {
    /// The noise, an xorshift.
    state: u32,
}

impl Dither {
    pub(super) fn new() -> Dither {
        Dither { state: SEED }
    }

    pub(super) fn dithered(&mut self, sample: f32) -> i16 {
        // Digital silence stays silent.
        if sample == 0.0 {
            return 0;
        }
        // Two even dice make a triangle from -1 to 1 step.
        let noise = self.even() - self.even();
        let value = (f64::from(sample) * SCALE_I16 + noise).round();
        value.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
    }

    /// 0 up to 1.
    fn even(&mut self) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        f64::from(self.state) / (f64::from(u32::MAX) + 1.0)
    }
}

/// Rounded and kept inside the format: +1.0 is one step past the largest value.
pub(super) fn to_i32(sample: f32) -> i32 {
    // The cast saturates.
    (f64::from(sample) * SCALE_I32).round() as i32
}

pub(super) fn to_i24(sample: f32) -> cpal::I24 {
    let value = (f64::from(sample) * SCALE_I24).round();
    let value = value.clamp(-SCALE_I24, SCALE_I24 - 1.0) as i32;
    // Clamped above, so there is always one.
    cpal::I24::new(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const I24_MAX: i32 = 8_388_607;
    const I24_MIN: i32 = -8_388_608;

    /// What the status calls unchanged: the ring's `f32` of a 16 or 24 bit value comes to
    /// a 24 or 32 bit card as the same value.
    #[test]
    fn whole_numbers_of_up_to_24_bits_reach_the_card_whole() {
        for value in (I24_MIN..=I24_MAX).step_by(101).chain([I24_MAX]) {
            let sample = (f64::from(value) / SCALE_I24) as f32;
            assert_eq!(to_i24(sample).inner(), value);
            assert_eq!(to_i32(sample), value << 8);
        }
    }

    #[test]
    fn full_scale_stays_inside_32_bits() {
        assert_eq!(to_i32(0.0), 0);
        assert_eq!(to_i32(1.0), i32::MAX);
        assert_eq!(to_i32(-1.0), i32::MIN);
        assert_eq!(to_i32(2.0), i32::MAX);
        assert_eq!(to_i32(-2.0), i32::MIN);
        assert_eq!(to_i32(0.5), 1 << 30);
    }

    #[test]
    fn full_scale_stays_inside_24_bits() {
        assert_eq!(to_i24(0.0).inner(), 0);
        assert_eq!(to_i24(1.0).inner(), I24_MAX);
        assert_eq!(to_i24(-1.0).inner(), I24_MIN);
        assert_eq!(to_i24(2.0).inner(), I24_MAX);
        assert_eq!(to_i24(0.5).inner(), 1 << 22);
    }

    /// Rounded to the nearest step, not cut towards zero.
    #[test]
    fn a_value_between_two_steps_is_rounded() {
        let step = 1.0 / 8_388_608.0;
        assert_eq!(to_i24(0.75 * step).inner(), 1);
        assert_eq!(to_i24(-0.75 * step).inner(), -1);
    }

    /// TPDF dither: two steps of triangular noise, whose mean is the value itself.
    #[test]
    fn dither_keeps_what_lies_between_two_steps() {
        const TIMES: usize = 100_000;
        let mut dither = Dither::new();
        let value = 100.25 / 32_768.0;
        let out: Vec<i16> = (0..TIMES).map(|_| dither.dithered(value)).collect();

        let mean = out.iter().map(|&s| f64::from(s)).sum::<f64>() / TIMES as f64;
        assert!((mean - 100.25).abs() < 0.02, "mean {mean}");
        assert!(out.iter().all(|&s| (99..=101).contains(&s)));
        assert!(out.contains(&99) && out.contains(&101));
    }

    #[test]
    fn dithered_full_scale_does_not_wrap() {
        let mut dither = Dither::new();
        for _ in 0..1000 {
            assert!(dither.dithered(1.0) >= i16::MAX - 1);
            assert!(dither.dithered(-1.0) <= i16::MIN + 1);
        }
    }

    #[test]
    fn silence_is_not_dithered() {
        let mut dither = Dither::new();
        assert!((0..1000).all(|_| dither.dithered(0.0) == 0));
    }
}
