//! Water under a hazy air.

use super::*;

/// What lies under the water is seen through the air already: the water adds none on top.
#[test]
fn a_haze_lies_but_once_over_shallow_water() {
    let Some(gpu) = gpu() else { return };
    let view = head(vec3(0.0, 2.0, -5.0), -std::f32::consts::FRAC_PI_2);
    let hazy = |mut pond: Pond| {
        pond.haze = 0.15;
        seen(&gpu, &mut pond, view)
    };
    let bed = |glow: f32| vec![floor(-0.5, Vec3::ONE).glow(glow)];
    let wet = hazy(Pond::new(bed(0.1), STILL));
    // Straight down the surface mirrors 2 %.
    let dry = hazy(Pond::dry(bed(0.098), STILL));
    let at = vec3(0.1, -0.5, -5.1);
    let (got, wanted) = (level_at(&wet, &view, at), level_at(&dry, &view, at));
    assert!((got - wanted).abs() < 4.0, "{got}, wanted {wanted}");
}
