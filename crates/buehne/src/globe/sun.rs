//! Where the sun stands over the earth at a time (to about a quarter of a degree).

use glam::Vec3;

use super::way;

/// Days from 1970 to noon of 1 January 2000, from which the formulas count.
const EPOCH_DAYS: f64 = 10957.5;

/// The way to the sun from the middle of the earth, `unix` seconds after 1970 (UTC).
pub fn over(unix: f64) -> Vec3 {
    let (lat, lon) = beneath(unix);
    way(lat, lon)
}

/// The place that has the sun straight above, in degrees.
pub fn beneath(unix: f64) -> (f32, f32) {
    let days = unix / 86_400.0 - EPOCH_DAYS;

    // The sun along its yearly way (ecliptic), then over equator and Greenwich.
    let mean = 280.46 + 0.985_647_4 * days;
    let anomaly = (357.528 + 0.985_600_3 * days).to_radians();
    let along = (mean + 1.915 * anomaly.sin() + 0.02 * (2.0 * anomaly).sin()).to_radians();
    let tilt = 23.439_f64.to_radians();
    let lat = (tilt.sin() * along.sin()).asin();
    let ascension = (tilt.cos() * along.sin()).atan2(along.cos()).to_degrees();
    let turned = 280.460_618_37 + 360.985_647_366_29 * days;
    let lon = (ascension - turned + 180.0).rem_euclid(360.0) - 180.0;

    (lat.to_degrees() as f32, lon as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_stands_where_the_almanac_says() {
        // 21 June 2026, 12:00 UTC: over the northern tropic, near Greenwich.
        let (lat, lon) = beneath(1_782_043_200.0);
        assert!((lat - 23.44).abs() < 0.1 && lon.abs() < 1.0, "{lat} {lon}");
        // 21 December 2026, 00:00 UTC: over the southern tropic, opposite Greenwich.
        let (lat, lon) = beneath(1_797_811_200.0);
        assert!(
            (lat + 23.43).abs() < 0.1 && lon.abs() > 178.0,
            "{lat} {lon}"
        );
    }
}
