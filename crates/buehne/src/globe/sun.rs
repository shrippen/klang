//! Where the sun stands over the earth at a time (to about a quarter of a degree).

use std::time::{SystemTime, UNIX_EPOCH};

/// Days from 1970 to noon of 1 January 2000, from which the formulas count.
const EPOCH_DAYS: f64 = 10957.5;
const DAY_SECONDS: f64 = 86_400.0;

/// The place that has the sun straight above at `time`: latitude, longitude in degrees.
pub fn beneath(time: SystemTime) -> (f32, f32) {
    // Before 1970 counts as 1970: no clock of a player stands there.
    let unix = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let days = unix.as_secs_f64() / DAY_SECONDS - EPOCH_DAYS;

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
    use std::time::Duration;

    use super::*;

    /// Seconds since 1970, latitude, longitude, from the almanac (NOAA's solar calculator).
    const KNOWN: [(u64, f32, f32); 4] = [
        // 21 June 2026, 12:00 UTC: over the northern tropic, near Greenwich.
        (1_782_043_200, 23.44, 0.45),
        // 21 December 2026, 00:00 UTC: over the southern tropic, opposite Greenwich.
        (1_797_811_200, -23.43, 179.5),
        // 20 March 2026, 14:46 UTC, the March equinox: on the equator.
        (1_774_017_960, 0.0, -39.6),
        // 3 November 2026, 12:00 UTC: the sun is 16 minutes early.
        (1_793_707_200, -15.2, -4.1),
    ];

    #[test]
    fn the_sun_stands_where_the_almanac_says() {
        for (unix, lat, lon) in KNOWN {
            let (is_lat, is_lon) = beneath(UNIX_EPOCH + Duration::from_secs(unix));
            let off = (is_lon - lon + 180.0).rem_euclid(360.0) - 180.0;
            assert!(
                (is_lat - lat).abs() < 0.3 && off.abs() < 0.6,
                "{unix}: {is_lat} {is_lon}"
            );
        }
    }
}
