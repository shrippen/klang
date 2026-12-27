//! Which preset comes next.

use std::collections::HashSet;

use crate::Motion;

/// Presets that do not come back this soon.
const RECENT: usize = 50;

/// Candidates a choice by energy is drawn from: a tenth of them, at least this many.
const NEAREST: usize = 8;
/// Presets one can go back through.
const HISTORY: usize = 200;

/// Chooses by index into the shelf. Draws nothing itself.
pub struct Picker {
    random: u64,
    /// Shown, the newest last: what `previous` goes back through.
    history: Vec<usize>,
    /// Presets that did not load.
    bad: HashSet<usize>,
}

impl Picker {
    pub fn new(seed: u64) -> Picker {
        Picker {
            random: seed,
            history: Vec::new(),
            bad: HashSet::new(),
        }
    }

    /// The next preset: of `only` (else of all of `motion`, one value per preset), none of
    /// the last ones shown and none that stands still (unless there is nothing else). With an
    /// `energy`, a measured preset near it in motion; unknown ones keep their share of the
    /// choices.
    pub fn next(
        &mut self,
        motion: &[Motion],
        only: Option<&[usize]>,
        energy: Option<f32>,
    ) -> Option<usize> {
        let usable = |i: &usize| *i < motion.len() && !self.bad.contains(i);
        let mut open: Vec<usize> = match only {
            Some(only) => only.iter().copied().filter(usable).collect(),
            None => (0..motion.len()).filter(usable).collect(),
        };
        open.sort_unstable();
        open.dedup();
        // what stands still only if there is nothing else
        if open.iter().any(|&i| motion[i] != Motion::Still) {
            open.retain(|&i| motion[i] != Motion::Still);
        }

        // With fewer presets than `RECENT` all but one wait, so they go round.
        let wait = RECENT.min(open.len().saturating_sub(1));
        let recent: HashSet<usize> = self
            .history
            .iter()
            .rev()
            .filter(|i| open.binary_search(i).is_ok())
            .take(wait)
            .copied()
            .collect();
        open.retain(|i| !recent.contains(i));

        if open.is_empty() {
            return None;
        }
        let mut index = open[self.below(open.len())];
        // by chance a measured one: then rather one of those near the energy
        if let Some(energy) = energy
            && matches!(motion[index], Motion::Measured(_))
        {
            index = self.near(motion, &open, energy)?;
        }
        self.chose(index);
        Some(index)
    }

    /// One of the measured of `open` nearest to `energy`.
    fn near(&mut self, motion: &[Motion], open: &[usize], energy: f32) -> Option<usize> {
        let mut known: Vec<(f32, usize)> = open
            .iter()
            .filter_map(|&i| match motion[i] {
                Motion::Measured(value) => Some(((value - energy).abs(), i)),
                Motion::Unknown | Motion::Still => None,
            })
            .collect();
        known.sort_by(|a, b| a.0.total_cmp(&b.0));
        known.truncate(NEAREST.max(known.len() / 10));

        if known.is_empty() {
            return None;
        }
        Some(known[self.below(known.len())].1)
    }

    /// Back to what was shown before the current one.
    pub fn previous(&mut self) -> Option<usize> {
        let current = self.history.pop()?;
        while let Some(&before) = self.history.last() {
            if !self.bad.contains(&before) {
                return Some(before);
            }
            self.history.pop();
        }
        self.history.push(current);
        None
    }

    /// `index` is shown because somebody asked for it.
    pub fn chose(&mut self, index: usize) {
        if self.history.len() == HISTORY {
            self.history.remove(0);
        }
        self.history.push(index);
    }

    /// `index` did not load: never again.
    pub fn failed(&mut self, index: usize) {
        self.bad.insert(index);
        self.history.retain(|&i| i != index);
    }

    /// 0..`end`, by SplitMix64.
    fn below(&mut self, end: usize) -> usize {
        self.random = self.random.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % end as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` presets, motion rising with the index.
    fn ramp(n: usize) -> Vec<Motion> {
        (0..n)
            .map(|i| Motion::Measured(i as f32 / (n - 1).max(1) as f32))
            .collect()
    }

    fn take(picker: &mut Picker, motion: &[Motion], count: usize) -> Vec<usize> {
        (0..count)
            .map(|_| picker.next(motion, None, None).unwrap())
            .collect()
    }

    #[test]
    fn nothing_to_choose_from() {
        assert_eq!(Picker::new(1).next(&[], None, None), None);
        assert_eq!(Picker::new(1).next(&ramp(5), Some(&[]), None), None);
    }

    #[test]
    fn no_repeat_within_the_last_ones() {
        let shown = take(&mut Picker::new(1), &ramp(200), 500);
        for window in shown.windows(RECENT + 1) {
            assert_eq!(window.iter().collect::<HashSet<_>>().len(), window.len());
        }
    }

    #[test]
    fn a_few_presets_go_round() {
        let shown = take(&mut Picker::new(1), &ramp(4), 40);
        for window in shown.windows(4) {
            assert_eq!(window.iter().collect::<HashSet<_>>().len(), 4);
        }
        assert_eq!(take(&mut Picker::new(1), &ramp(1), 3), [0, 0, 0]);
    }

    #[test]
    fn same_seed_same_order() {
        let motion = ramp(100);
        assert_eq!(
            take(&mut Picker::new(7), &motion, 20),
            take(&mut Picker::new(7), &motion, 20)
        );
        assert_ne!(
            take(&mut Picker::new(7), &motion, 20),
            take(&mut Picker::new(8), &motion, 20)
        );
    }

    #[test]
    fn energy_chooses_near_motion() {
        let motion = ramp(200);
        let mut picker = Picker::new(3);
        for energy in [0.0, 0.5, 1.0] {
            for _ in 0..30 {
                let i = picker.next(&motion, None, Some(energy)).unwrap();
                let Motion::Measured(got) = motion[i] else {
                    panic!("{:?}", motion[i]);
                };
                assert!((got - energy).abs() < 0.3, "{energy}: {got}");
            }
        }
    }

    #[test]
    fn only_from_the_given_ones() {
        let motion = ramp(100);
        let favourites = [3, 40, 77, 500];
        let mut picker = Picker::new(1);
        for _ in 0..30 {
            let i = picker.next(&motion, Some(&favourites), Some(0.9)).unwrap();
            assert!(favourites[..3].contains(&i));
        }
    }

    #[test]
    fn back_to_the_previous() {
        let motion = ramp(100);
        let mut picker = Picker::new(1);
        assert_eq!(picker.previous(), None);
        let shown = take(&mut picker, &motion, 3);
        picker.chose(99);
        assert_eq!(picker.previous(), Some(shown[2]));
        assert_eq!(picker.previous(), Some(shown[1]));
        assert_eq!(picker.previous(), Some(shown[0]));
        assert_eq!(picker.previous(), None);
    }

    #[test]
    fn a_failed_one_never_comes_again() {
        let motion = ramp(3);
        let mut picker = Picker::new(1);
        picker.chose(1);
        picker.failed(1);
        assert!(!take(&mut picker, &motion, 20).contains(&1));
        picker.failed(0);
        picker.failed(2);
        assert_eq!(picker.next(&motion, None, None), None);
    }

    #[test]
    fn unknown_ones_stay_in_play_with_their_share() {
        // every other one measured
        let motion: Vec<Motion> = (0..200)
            .map(|i| match i % 2 {
                0 => Motion::Measured(i as f32 / 199.0),
                _ => Motion::Unknown,
            })
            .collect();
        let mut picker = Picker::new(5);
        let mut unknown = 0;
        for _ in 0..400 {
            let i = picker.next(&motion, None, Some(1.0)).unwrap();
            match motion[i] {
                // the upper half: the last ones shown, near the energy, have to wait
                Motion::Measured(got) => assert!(got > 0.5, "{got}"),
                Motion::Unknown => unknown += 1,
                Motion::Still => panic!("none in this shelf"),
            }
        }
        assert!((150..250).contains(&unknown), "{unknown}");
    }

    #[test]
    fn all_unknown_go_by_chance() {
        let motion = vec![Motion::Unknown; 100];
        let shown = take_at(&mut Picker::new(1), &motion, 0.9, 40);
        assert!(shown.iter().any(|&i| i < 30) && shown.iter().any(|&i| i > 70));
    }

    fn take_at(picker: &mut Picker, motion: &[Motion], energy: f32, count: usize) -> Vec<usize> {
        (0..count)
            .map(|_| picker.next(motion, None, Some(energy)).unwrap())
            .collect()
    }

    #[test]
    fn what_stands_still_is_not_chosen() {
        // every third one
        let mut motion = ramp(90);
        motion
            .iter_mut()
            .step_by(3)
            .for_each(|m| *m = Motion::Still);
        let mut picker = Picker::new(1);
        for energy in [None, Some(0.0), Some(1.0)] {
            for _ in 0..100 {
                let i = picker.next(&motion, None, energy).unwrap();
                assert_ne!(motion[i], Motion::Still, "{i} {energy:?}");
            }
        }
        let favourites = [0, 1, 3];
        assert_eq!(picker.next(&motion, Some(&favourites), None), Some(1));
    }

    #[test]
    fn one_still_is_chosen_if_there_is_nothing_else() {
        let motion = [Motion::Still; 3];
        let mut picker = Picker::new(1);
        assert!(picker.next(&motion, None, Some(0.5)).is_some());
        // by hand it stays reachable
        let mixed = [Motion::Still, Motion::Unknown];
        picker.chose(0);
        picker.chose(1);
        assert_eq!(picker.previous(), Some(0));
        picker.failed(1);
        assert_eq!(picker.next(&mixed, None, None), Some(0));
    }
}
