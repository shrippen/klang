use super::*;

const SECONDS: f64 = 20.0;
const SCREENS: [f32; 7] = [60.0, 59.94, 75.0, 120.0, 144.0, 165.0, 240.0];
const LIMITS: [u32; 4] = [30, 60, 120, 0];

fn at(start: Instant, seconds: f64) -> Instant {
    start + Duration::from_secs_f64(seconds)
}

/// The refreshes of `refresh` a second at which a picture is drawn, the window showing
/// every one. Each comes up to `jitter` s late or early, in turn.
fn drawn(limit: u32, refresh: f32, jitter: f64) -> Vec<u32> {
    let mut pacer = Pacer::default();
    pacer.limit(limit);
    let start = Instant::now() + Duration::from_secs(1);
    let refreshes = (SECONDS * f64::from(refresh)) as u32;
    (0..refreshes)
        .filter(|&i| {
            let off = [0.0, jitter, -jitter][i as usize % 3];
            let now = at(start, f64::from(i) / f64::from(refresh) + off);
            let due = pacer.wait(now, refresh).is_none();
            if due {
                pacer.drew(now, refresh);
            }
            due
        })
        .collect()
}

fn every(limit: u32, refresh: f32) -> bool {
    limit == 0 || limit as f32 >= refresh * AS_SCREEN
}

#[test]
fn never_more_than_asked_for_and_hardly_fewer() {
    for refresh in SCREENS {
        for limit in LIMITS {
            let got = drawn(limit, refresh, 0.0).len() as f64 / SECONDS;
            let want = match every(limit, refresh) {
                true => f64::from(refresh),
                false => f64::from(limit),
            };
            assert!((got - want).abs() < 0.1, "{limit} on {refresh}: {got}");
        }
    }
}

#[test]
fn the_refreshes_are_shared_as_evenly_as_they_can_be() {
    for refresh in SCREENS {
        for limit in LIMITS {
            let apart = match every(limit, refresh) {
                true => 1.0,
                false => f64::from(refresh) / f64::from(limit),
            };
            let got = drawn(limit, refresh, 0.0);
            for pair in got.windows(2) {
                let steps = f64::from(pair[1] - pair[0]);
                assert!((steps - apart).abs() < 1.0, "{limit} on {refresh}: {steps}");
            }
        }
    }
}

#[test]
fn a_refresh_that_jitters_does_not_halve_the_rate() {
    for (limit, refresh) in [
        (60, 60.0),
        (60, 59.94),
        (60, 120.0),
        (30, 60.0),
        (30, 120.0),
    ] {
        let got = drawn(limit, refresh, 0.001);
        let apart = (refresh / limit as f32).round().max(1.0) as u32;
        let odd: Vec<u32> = got
            .windows(2)
            .map(|p| p[1] - p[0])
            .filter(|&steps| steps != apart)
            .collect();
        assert!(odd.is_empty(), "{limit} on {refresh}: {odd:?}");
    }
}

/// A variable rate, or a window nothing else draws in: the pictures come when asked for,
/// by a timer of whole milliseconds that may be a little late.
#[test]
fn asked_for_by_a_timer_the_rate_holds() {
    for limit in [30, 60, 120] {
        let mut pacer = Pacer::default();
        pacer.limit(limit);
        let start = Instant::now() + Duration::from_secs(1);
        let (mut now, mut drawn, mut i) = (0.0, 0u32, 0u32);
        while now < SECONDS {
            match pacer.wait(at(start, now), 144.0) {
                None => {
                    pacer.drew(at(start, now), 144.0);
                    drawn += 1;
                }
                Some(wait) => {
                    i += 1;
                    let late = f64::from(i % 3) * 0.0005;
                    now += (wait.as_secs_f64() * 1000.0).ceil() / 1000.0 + late;
                }
            }
        }
        let got = f64::from(drawn) / SECONDS;
        assert!((got - f64::from(limit)).abs() < 1.0, "{limit}: {got}");
    }
}

#[test]
fn after_a_rest_no_pictures_are_made_up_for() {
    let mut pacer = Pacer::default();
    pacer.limit(60);
    let start = Instant::now() + Duration::from_secs(1);
    pacer.drew(at(start, 0.0), 144.0);
    pacer.drew(at(start, 5.0), 144.0);
    assert!(pacer.wait(at(start, 5.007), 144.0).is_some());
}

/// A new size is drawn at once, again and again while the window is dragged.
#[test]
fn pictures_drawn_before_their_time_do_not_put_off_the_next() {
    let mut pacer = Pacer::default();
    pacer.limit(30);
    let start = Instant::now() + Duration::from_secs(1);
    for i in 0..60 {
        pacer.drew(at(start, f64::from(i) / 144.0), 144.0);
    }
    let last = at(start, 59.0 / 144.0);
    let wait = pacer.wait(last, 144.0).expect("just drawn");
    assert!(wait <= Duration::from_secs_f64(1.0 / 30.0), "{wait:?}");
}

#[test]
fn a_screen_that_tells_no_rate_counts_as_sixty() {
    let mut pacer = Pacer::default();
    pacer.limit(30);
    let now = Instant::now() + Duration::from_secs(1);
    pacer.drew(now, 0.0);
    assert!(pacer.wait(now, 0.0).is_some());
}

#[test]
fn a_preset_is_told_the_pictures_it_gets() {
    assert_eq!(fps(60, 144.0), 60);
    assert_eq!(fps(120, 59.94), 60);
    assert_eq!(fps(0, 143.98), 144);
    assert_eq!(fps(0, 0.0), 60);
}

/// A window that waits for no refresh (vsync off) draws as often as it can.
#[test]
fn without_a_vsync_the_rate_holds_too() {
    for (limit, refresh) in [(60, 60.0), (60, 59.94), (120, 120.0), (60, 144.0)] {
        let mut pacer = Pacer::default();
        pacer.limit(limit);
        let start = Instant::now() + Duration::from_secs(1);
        let drawn = (0..(SECONDS * 1000.0) as u32)
            .filter(|&ms| {
                let now = at(start, f64::from(ms) / 1000.0);
                let due = pacer.wait(now, refresh).is_none();
                if due {
                    pacer.drew(now, refresh);
                }
                due
            })
            .count();
        let got = drawn as f64 / SECONDS;
        assert!(
            got <= f64::from(limit) * 1.01,
            "{limit} on {refresh}: {got}"
        );
    }
}

/// The card has as long as the rate drawn leaves it, but never so long that the window's
/// own picture, behind it in the card's queue, misses its refresh.
#[test]
fn the_card_has_the_time_of_the_rate_drawn_within_a_refresh() {
    for (limit, refresh, want) in [
        // as the screen, or above it: 60 % of a refresh
        (0, 144.0, 4.17),
        (120, 60.0, 10.0),
        (60, 60.0, 10.0),
        (60, 0.0, 10.0),
        // 60 % of a picture's time
        (120, 144.0, 5.0),
        // never more than 80 % of a refresh
        (60, 144.0, 5.56),
        (30, 144.0, 5.56),
        (30, 60.0, 13.33),
    ] {
        let mut pacer = Pacer::default();
        pacer.limit(limit);
        let got = pacer.budget(refresh);
        assert!((got - want).abs() < 0.01, "{limit} on {refresh}: {got}");
    }
}
