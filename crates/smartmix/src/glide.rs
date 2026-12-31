//! The way back to a song's own tempo after a mix brought it to another: slow, and without a
//! corner at either end.
//!
//! ```text
//!  change per bar      ______________
//!                     /              \
//!               _____/                \_____
//!                   mix ends            own tempo
//! ```
//! The deck plays like a turntable, so the pitch glides with the tempo.

use klang_dsp::Plan;

/// The most the tempo changes from one bar to the next: 0.4 %, about 7 cents, under what is
/// heard of a slow glide. From 6 % off it takes 16 bars.
const MOST_PER_BAR: f64 = 0.004;
/// Bars over which the change sets in, and dies away.
const EASE_BARS: f64 = 1.;
/// A tempo this near its own (under a cent) needs no way back.
const THERE: f64 = 0.0005;

/// The share of the way gone `u` of `bars` bars in.
fn gone(u: f64, bars: f64) -> f64 {
    // The area under the change per bar, whose height makes it 1.
    let most = 1. / (bars - EASE_BARS);
    if u < EASE_BARS {
        return most * u * u / (2. * EASE_BARS);
    }
    if u <= bars - EASE_BARS {
        return most * (u - EASE_BARS / 2.);
    }
    let left = (bars - u).max(0.);
    1. - most * left * left / (2. * EASE_BARS)
}

/// Lets the incoming speed of `plan` go back to 1 after the mix, over bars of `bar_s` heard
/// seconds.
pub(crate) fn glide_back(plan: &mut Plan, bar_s: f64) {
    let Some(&from) = plan.incoming.speed.last() else {
        return;
    };
    let off = f64::from(from) - 1.;
    if off.abs() < THERE {
        return;
    }

    let bars = (off.abs() / MOST_PER_BAR + EASE_BARS).max(2. * EASE_BARS);
    let end = plan.length + bars * bar_s;
    while (plan.incoming.speed.len() - 1) as f64 * plan.step < end {
        let t = plan.incoming.speed.len() as f64 * plan.step;
        let u = ((t - plan.length) / bar_s).min(bars);
        let speed = 1. + off * (1. - gone(u, bars));
        plan.incoming.speed.push(speed as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR_S: f64 = 2.;

    fn gliding(speed: f32) -> Plan {
        let mut plan = Plan::crossfade(100., 4.);
        plan.incoming.speed.fill(speed);
        glide_back(&mut plan, BAR_S);
        plan
    }

    #[test]
    fn six_percent_take_sixteen_bars_without_a_corner() {
        for from in [0.94, 1.06] {
            let plan = gliding(from);
            let at = |t: f64| f64::from(plan.incoming_at(t).speed);
            let bars = (plan.incoming_end() - plan.length) / BAR_S;
            assert!((15.9..16.1).contains(&bars), "{bars}");

            let mut last = 0.;
            for bar in 0..17 {
                let t = plan.length + f64::from(bar) * BAR_S;
                let step = at(t + BAR_S) - at(t);
                assert!(step.abs() <= MOST_PER_BAR + 1e-6, "bar {bar}: {step}");
                assert!(step * (1. - f64::from(from)) >= -1e-6, "turns back");
                // The change itself sets in and dies away: no corner.
                assert!((step - last).abs() <= MOST_PER_BAR * 0.6, "bar {bar}");
                last = step;
            }
            assert_eq!(at(plan.incoming_end()), 1.);
            assert!(plan.is_whole());
        }
    }

    #[test]
    fn a_tempo_as_good_as_its_own_stays() {
        assert!(!gliding(1.0002).glides());
        assert!(gliding(1.002).glides());
    }
}
