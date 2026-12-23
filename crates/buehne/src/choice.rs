//! Which of a scene's lamps are drawn, and which of those throw shadows. Nothing here may
//! pop: what enters or leaves the choice does so softly, by its weight alone, so no
//! memory of earlier frames is needed and two alike never take turns.

use glam::Vec3;

use crate::light::{Lamp, smoothstep};
use crate::pass::store::{LAMPS, SPOTS};
use crate::quality::Quality;

/// Metres from the eye within which a lamp lights what fills most of the picture: it goes
/// before all others, less so towards the second value.
const AT_HAND: [f32; 2] = [3.0, 4.0];
/// How far above the first lamp left out (as a share of it) a lamp comes to full light,
/// and a shadow to full strength.
const FADE: f32 = 0.3;

/// How much of a thing of weight `own` is there when the best one left out weighs `cut`.
fn share(own: f32, cut: f32) -> f32 {
    if cut <= 0.0 {
        return 1.0;
    }
    smoothstep(1.0, 1.0 + FADE, own / cut)
}

/// The lamps worth drawing: the brightest where the eye is; those with a shadow first. The
/// weakest of them are dimmed, so none pops as it enters or leaves the choice. With them
/// comes the strength of each shadow, one for each of the first lamps.
pub(crate) fn chosen(lamps: &[Lamp], at: Vec3, quality: &Quality) -> (Vec<Lamp>, Vec<f32>) {
    let weight = |l: &Lamp| {
        let far = l.at.distance(at);
        let at_hand = 1.0 - smoothstep(AT_HAND[0], AT_HAND[1], far);
        l.colour.max_element() * l.reach / (4.0 + far) * (1.0 + 1000.0 * at_hand)
    };
    let mut all: Vec<Lamp> = lamps
        .iter()
        .filter(|l| l.colour.max_element() > 1e-3)
        .copied()
        .collect();
    all.sort_by(|a, b| weight(b).total_cmp(&weight(a)));

    // Strongest first, as they are sorted: the shadows that are not there are at the end.
    let slots = quality.spots.min(SPOTS);
    let spots: Vec<f32> = all.iter().filter(|l| l.shadow).map(weight).collect();
    let next = spots.get(slots).copied().unwrap_or(0.0);
    let shades: Vec<f32> = spots
        .iter()
        .take(slots)
        .map(|&w| share(w, next))
        .take_while(|&s| s > 0.0)
        .collect();

    let most = quality.lamps.min(LAMPS);
    let cut = all.get(most).map_or(0.0, weight);
    all.truncate(most);
    if cut > 0.0 {
        for lamp in &mut all {
            lamp.colour *= share(weight(lamp), cut);
        }
    }

    // Stable: the shadows' lamps stay in the order of their strengths.
    all.sort_by_key(|l| !l.shadow);
    (all, shades)
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;

    #[test]
    fn near_bright_lamps_win_and_spots_come_first() {
        let bulb = |x: f32, power: f32| Lamp::bulb(Vec3::X * x, 20.0, Vec3::splat(power));
        let spot = Lamp::spot(Vec3::X * 3.0, 20.0, Vec3::ONE, Vec3::NEG_Y, 0.5);
        let mut quality = Quality::HIGH;
        quality.lamps = 3;
        let all = [
            bulb(500.0, 1.0),
            bulb(1.0, 2.0),
            bulb(1.0, 0.0),
            spot,
            bulb(2.0, 1.0),
        ];
        let (lamps, shadows) = chosen(&all, Vec3::ZERO, &quality);
        assert_eq!((lamps.len(), shadows.len()), (3, 1));
        assert!(lamps[0].shadow && lamps.iter().all(|l| l.at.x < 10.0));
    }

    #[test]
    fn a_lamp_leaving_the_choice_fades() {
        let mut quality = Quality::HIGH;
        quality.lamps = 4;
        // A row of lamps of unlike strength, ridden past at 12 m/s.
        let power = |i: usize| 1.0 + (i % 3) as f32;
        let brightness = |frame: usize| {
            let at = |i: usize| vec3(i as f32 * 5.0 - frame as f32 * 0.2, 0.0, -8.0);
            let all: Vec<_> = (0..24)
                .map(|i| Lamp::bulb(at(i), 20.0, Vec3::splat(power(i))))
                .collect();
            let (lamps, _) = chosen(&all, Vec3::ZERO, &quality);
            let shown = |i: usize| lamps.iter().find(|l| l.at == at(i));
            (0..24)
                .map(|i| shown(i).map_or(0.0, |l| l.colour.x / power(i)))
                .collect::<Vec<f32>>()
        };
        let mut before = brightness(0);
        for frame in 1..600 {
            let now = brightness(frame);
            for (i, (a, b)) in before.iter().zip(&now).enumerate() {
                assert!(
                    (a - b).abs() < 0.2,
                    "lamp {i} jumps from {a} to {b} in frame {frame}"
                );
            }
            before = now;
        }
    }

    /// How much of its shadow each of the spots at `at` throws.
    fn shadows(at: &[Vec3], quality: &Quality) -> Vec<f32> {
        let spot = |at| Lamp::spot(at, 20.0, Vec3::ONE, Vec3::NEG_Y, 0.5);
        let all: Vec<_> = at.iter().copied().map(spot).collect();
        let (lamps, shades) = chosen(&all, Vec3::ZERO, quality);
        let of = |at| lamps.iter().zip(&shades).find(|(l, _)| l.at == at);
        at.iter()
            .map(|&at| of(at).map_or(0.0, |(_, &s)| s))
            .collect()
    }

    #[test]
    fn a_shadow_leaving_the_choice_fades() {
        // A row of spots ridden past at 12 m/s.
        for quality in [Quality::HIGH, Quality::MIDDLE, Quality::LOW] {
            let row = |frame: usize| -> Vec<Vec3> {
                let x = |i: usize| i as f32 * 5.0 - frame as f32 * 0.2;
                (0..24).map(|i| vec3(x(i), 4.0, -8.0)).collect()
            };
            let mut before = shadows(&row(0), &quality);
            for frame in 1..600 {
                let now = shadows(&row(frame), &quality);
                for (i, (a, b)) in before.iter().zip(&now).enumerate() {
                    assert!(
                        (a - b).abs() < 0.2,
                        "shadow {i} jumps from {a} to {b} in frame {frame}"
                    );
                }
                before = now;
            }
        }
    }

    #[test]
    fn two_spots_alike_do_not_take_turns() {
        // Their weights cross again and again, by a hair.
        let at = |sway: f32| [vec3(-6.0 - sway, 4.0, -8.0), vec3(6.0, 4.0, -8.0)];
        for sway in [0.01, -0.01, 0.01] {
            let both = shadows(&at(sway), &Quality::LOW);
            assert!(both.iter().all(|&s| s < 0.2), "{both:?} at {sway}");
        }
    }
}
