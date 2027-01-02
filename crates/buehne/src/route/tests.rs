//! The owner's rules, as properties of the ways made of made-up songs.

use std::time::Instant;

use super::lay::BANK_WILD;
use super::pace::{GRADE_CALM, GRADE_WILD, HEAVE_WILD};
use super::script::LEAP_ENERGY;
use super::turns::{RADIUS, SIDE_CALM, SIDE_WILD};
use super::*;

#[path = "../../examples/route/courses.rs"]
pub(crate) mod courses;

const SEEDS: u64 = 20;
/// Between two looks at a way, in seconds.
const LOOK: f64 = 0.05;

fn ways() -> Vec<(&'static str, Course, u64, Leg)> {
    let mut out = Vec::new();
    for (name, course) in courses::all() {
        for seed in 0..SEEDS {
            let leg = plan(&course, &End::start(0.3), seed);
            out.push((name, course.clone(), seed, leg));
        }
    }
    out
}

fn looks(leg: &Leg) -> impl Iterator<Item = f64> {
    (0..=(leg.seconds() / LOOK) as usize).map(|i| i as f64 * LOOK)
}

/// In a leap or while it is pulled out of.
fn aloft(leg: &Leg, t: f64) -> bool {
    let mut leaps = leg.events().iter().filter(|e| e.kind == Kind::Leap);
    leaps.any(|e| t > e.from - 0.2 && t < e.to + 3.0)
}

/// Slope, bank and both accelerations stay within what the song's energy allows, and
/// nothing jumps or kinks.
fn rides_well(name: &str, energy: f64, leg: &Leg) {
    let grade = curve::mix(GRADE_CALM, GRADE_WILD, energy);
    let side = curve::mix(SIDE_CALM, SIDE_WILD, energy);
    let mut before = leg.at(0.0);
    let mut rates = None;
    for t in looks(leg).skip(1) {
        let now = leg.at(t);
        let yaw = f64::from(now.heading - before.heading) / LOOK;
        let v = f64::from(now.speed);
        let push = f64::from(now.speed - before.speed) / LOOK;
        let pitching = f64::from(now.pitch - before.pitch) / LOOK;
        assert!((-0.01..40.0).contains(&v), "{name} {t}: speed {v}");
        assert!(push.abs() < 7.0, "{name} {t}: push {push}");
        assert!(
            (v * yaw).abs() < side * 1.05 + 0.05,
            "{name} {t}: side {}",
            v * yaw
        );
        assert!(
            v / yaw.abs().max(1e-9) > RADIUS * 0.9 || v < 2.0,
            "{name} {t}: tight"
        );
        assert!(f64::from(now.bank.abs()) <= BANK_WILD, "{name} {t}: bank");
        let step = now.at.distance(before.at);
        assert!(step < 45.0 * LOOK * 1.3, "{name} {t}: a jump of {step}");
        if !aloft(leg, t) {
            let slope = f64::from(now.pitch).tan().abs();
            assert!(slope < grade + 0.06, "{name} {t}: slope {slope}");
            assert!(
                (v * pitching).abs() < HEAVE_WILD + 2.0,
                "{name} {t}: heave {}",
                v * pitching
            );
        }
        // No kink: the rates themselves change little from one look to the next.
        let these = (yaw, pitching, push);
        if let Some((a, b, c)) = rates {
            let (yaw_by, pitch_by, push_by): (f64, f64, f64) =
                (these.0 - a, these.1 - b, these.2 - c);
            assert!(yaw_by.abs() < 0.06, "{name} {t}: curve kinks {yaw_by}");
            assert!(push_by.abs() < 0.5, "{name} {t}: speed kinks {push_by}");
            let most = if aloft(leg, t) { 0.6 } else { 0.03 };
            assert!(pitch_by.abs() < most, "{name} {t}: slope kinks {pitch_by}");
        }
        rates = Some(these);
        before = now;
    }
}

#[test]
fn every_way_stays_within_its_limits() {
    for (name, course, _, leg) in ways() {
        rides_well(name, f64::from(course.energy), &leg);
    }
}

/// Calm songs ride far more gently than wild ones.
#[test]
fn energy_makes_it_wild() {
    let most = |name: &str| {
        let (_, course) = courses::all()
            .into_iter()
            .find(|c| c.0 == name)
            .expect(name);
        let leg = plan(&course, &End::start(0.0), 3);
        looks(&leg).fold([0.0_f32; 3], |m, t| {
            let now = leg.at(t);
            [
                m[0].max(now.pitch.abs()),
                m[1].max(now.bank.abs()),
                m[2].max(now.speed),
            ]
        })
    };
    let (calm, wild) = (most("calm"), most("techno"));
    assert!(
        calm[0] < 0.08 && calm[1] < 0.22 && calm[2] < 18.5,
        "{calm:?}"
    );
    assert!(
        wild[0] > 0.17 && wild[1] > 0.5 && wild[2] > 27.0,
        "{wild:?}"
    );
}

/// The nearest two points of `posts` that are more than `NEAR` apart along the way.
fn closest(posts: &[Post]) -> f64 {
    let skip = (NEAR / POST_APART) as usize;
    let some: Vec<&Post> = posts.iter().step_by(8).collect();
    let mut closest = f64::MAX;
    for (i, a) in some.iter().enumerate() {
        for b in some.iter().skip(i + skip / 8 + 1) {
            if b.at.x - a.at.x > APART * 2.0 {
                continue;
            }
            let apart = (a.at.x - b.at.x).hypot(a.at.z - b.at.z);
            closest = closest.min(apart);
        }
    }
    closest
}

#[test]
fn the_way_never_comes_back_to_itself() {
    for (name, _, seed, leg) in ways() {
        let near = closest(leg.posts());
        assert!(near >= APART, "{name} {seed}: {near} m");
    }
    // Nor across songs.
    let mut end = End::start(0.0);
    let mut posts = Vec::new();
    for (_, course) in courses::all() {
        let leg = plan(&course, &end, 11);
        posts.extend_from_slice(leg.posts());
        end = leg.end();
    }
    assert!(closest(&posts) >= APART);
}

#[test]
fn one_song_goes_over_into_the_next() {
    let courses = courses::all();
    for (i, (name, first)) in courses.iter().enumerate() {
        let (next, second) = &courses[(i + 3) % courses.len()];
        let a = plan(first, &End::start(1.0), 5);
        let b = plan(second, &a.end(), 6);
        let (end, start) = (a.at(a.seconds()), b.at(0.0));
        let which = format!("{name} to {next}");
        assert!(
            end.at.distance(start.at) < 1e-6,
            "{which}: {:?} {:?}",
            end.at,
            start.at
        );
        assert!(
            (end.heading - start.heading).abs() < 1e-4,
            "{which}: heading"
        );
        assert!((end.pitch - start.pitch).abs() < 0.01, "{which}: pitch");
        assert!((end.bank - start.bank).abs() < 0.01, "{which}: bank");
        assert!((end.speed - start.speed).abs() < 0.01, "{which}: speed");
        let (last, first) = (a.posts().last().expect("a post"), &b.posts()[0]);
        let apart = last.at.distance(first.at);
        assert!(
            (1.0..3.0).contains(&apart),
            "{which}: posts {apart} m apart"
        );
        assert!(
            (last.form.deep - first.form.deep).abs() < 3.0,
            "{which}: land"
        );
        rides_well(&which, f64::from(second.energy), &b);
    }
}

#[test]
fn the_same_input_gives_the_same_way() {
    for (name, course) in courses::all() {
        let [a, b] = [0; 2].map(|_| plan(&course, &End::start(0.0), 9));
        assert_eq!(a.end(), b.end(), "{name}");
        assert_eq!(a.events(), b.events(), "{name}");
        for t in looks(&a).step_by(7) {
            let (a, b) = (a.at(t), b.at(t));
            assert_eq!(
                a.at.to_array().map(f64::to_bits),
                b.at.to_array().map(f64::to_bits)
            );
            assert_eq!(a.bank.to_bits(), b.bank.to_bits());
        }
        let other = plan(&course, &End::start(0.0), 10);
        assert_ne!(
            a.end().at,
            other.end().at,
            "{name}: the seed changes nothing"
        );
    }
}

#[test]
fn posts_are_evenly_laid() {
    for (name, _, seed, leg) in ways() {
        for pair in leg.posts().windows(2) {
            let flat = (pair[1].at.x - pair[0].at.x).hypot(pair[1].at.z - pair[0].at.z);
            assert!((1.9..2.01).contains(&flat), "{name} {seed}: {flat}");
        }
    }
}

#[test]
fn only_energetic_songs_leap_and_only_once() {
    let mut leapt = 0;
    for (name, course, seed, leg) in ways() {
        let leaps = leg.events().iter().filter(|e| e.kind == Kind::Leap).count();
        assert!(leaps <= 1, "{name} {seed}");
        if f64::from(course.energy) < LEAP_ENERGY {
            assert_eq!(leaps, 0, "{name} {seed}");
        }
        leapt += leaps;
        let Some(leap) = leg.events().iter().find(|e| e.kind == Kind::Leap) else {
            continue;
        };
        // After a silence, and through the air it goes down.
        let quiet = leg.events().iter().filter(|e| e.kind == Kind::Plateau);
        assert!(
            quiet.into_iter().any(|e| (e.to - leap.from).abs() < 0.1),
            "{name}"
        );
        assert!(
            leg.at(leap.to).pitch < -0.3,
            "{name}: {}",
            leg.at(leap.to).pitch
        );
    }
    assert!(leapt >= 2 * SEEDS as usize, "{leapt}");
}

/// A calm song with silences sees a lookout, a tunnel or a bridge instead, by turns.
#[test]
fn silences_open_onto_sights() {
    let (_, mut course) = courses::all().swap_remove(3);
    course.energy = 0.2;
    for seed in 0..SEEDS {
        let leg = plan(&course, &End::start(0.0), seed);
        let sight = |k: Kind| matches!(k, Kind::Lookout | Kind::Tunnel | Kind::Bridge);
        let seen: Vec<Kind> = leg
            .events()
            .iter()
            .map(|e| e.kind)
            .filter(|k| sight(*k))
            .collect();
        assert!(seen.len() >= 3, "{seed}: {seen:?}");
        assert!(seen.windows(2).all(|w| w[0] != w[1]), "{seed}: {seen:?}");
    }
}

#[test]
fn full_songs_turn_around_a_place_after_a_gorge() {
    for (name, course, seed, leg) in ways() {
        let turns = leg.events().iter().filter_map(|e| match e.kind {
            Kind::Turn { centre, radius, .. } => Some((e, centre, f64::from(radius))),
            _ => None,
        });
        let mut count = 0;
        for (event, centre, radius) in turns {
            count += 1;
            let (a, b) = (leg.at(event.from), leg.at(event.to));
            let swung = a.heading - b.heading;
            assert!(swung > 1.0, "{name} {seed}: swings {swung} to the left");
            // The place lies inside the turn: the train stays clear of it.
            for t in looks(&leg) {
                let at = leg.at(t).at;
                let far = (at.x - centre.x).hypot(at.z - centre.z);
                assert!(far > radius * 0.5, "{name} {seed} {t}: {far} of {radius}");
            }
        }
        if name == "techno" || name == "flat" {
            assert!(count >= 3, "{name} {seed}: {count} turns");
            let gorges = leg
                .events()
                .iter()
                .filter(|e| e.kind == Kind::Gorge)
                .count();
            assert!(gorges >= 2, "{name} {seed}: {gorges} gorges");
        }
        assert!(course.loud.iter().any(|l| *l > 0.0) || count == 0, "{name}");
    }
}

/// Louder is downhill and faster, quieter uphill and slower, and silence a high plain.
#[test]
fn the_slope_follows_the_change() {
    let step = |from: f32, to: f32| {
        let loud = (0..1200).map(|i| if i < 600 { from } else { to }).collect();
        let course = Course {
            loud,
            bars: Vec::new(),
            energy: 0.8,
        };
        let leg = plan(&course, &End::start(0.0), 1);
        // Just after the change, over one wave of two bars.
        let slopes = (0..48).map(|i| leg.at(60.0 + f64::from(i) * 0.1).pitch);
        let slope = slopes.sum::<f32>() / 48.0;
        (slope, leg.at(75.0).speed - leg.at(52.0).speed)
    };
    let (pitch, faster) = step(0.35, 0.9);
    assert!(pitch < -0.07 && faster > 5.0, "louder: {pitch} {faster}");
    let (pitch, faster) = step(0.9, 0.35);
    assert!(pitch > 0.07 && faster < -5.0, "quieter: {pitch} {faster}");

    for (name, course, seed, leg) in ways() {
        if name != "techno" {
            continue;
        }
        let quiet = leg
            .events()
            .iter()
            .filter(|e| e.kind == Kind::Plateau)
            .count();
        assert!(
            quiet >= 3,
            "{name} {seed}: {quiet} of {}",
            course.loud.len()
        );
    }
}

/// A song of one loudness still changes all the way through.
#[test]
fn a_flat_song_is_never_dull_for_long() {
    for (name, _, seed, leg) in ways() {
        if name != "flat" {
            continue;
        }
        let mut last = 0.0;
        let ends = leg.events().iter().map(|e| (e.from, e.to));
        for (from, to) in ends.chain([(leg.seconds(), leg.seconds())]) {
            assert!(from - last < 100.0, "{seed}: nothing from {last} to {from}");
            last = f64::max(last, to);
        }
        // In each minute it turns both ways and goes up and down.
        for minute in 0..6 {
            let looks: Vec<Moment> = (0..600)
                .map(|i| leg.at(f64::from(minute * 60) + f64::from(i) * 0.1))
                .collect();
            let has = |part: fn(&Moment) -> f32, least: f32| {
                looks.iter().any(|m| part(m) > least) && looks.iter().any(|m| part(m) < -least)
            };
            assert!(
                has(|m| m.bank, 0.03),
                "{seed} minute {minute}: one way only"
            );
            assert!(has(|m| m.pitch, 0.012), "{seed} minute {minute}: level");
            let speeds = looks.iter().map(|m| m.speed);
            let (low, high) = speeds.fold((f32::MAX, 0.0_f32), |(a, b), v| (a.min(v), b.max(v)));
            assert!(
                high - low > 2.0,
                "{seed} minute {minute}: {low} to {high} m/s"
            );
        }
    }
}

#[test]
fn odd_songs_do_not_fail() {
    let odd = [
        Course::default(),
        Course {
            loud: vec![1.0],
            bars: vec![5.0, 1.0, -3.0],
            energy: 7.0,
        },
        Course {
            loud: vec![0.5; 200],
            bars: vec![0.0; 40],
            energy: -1.0,
        },
    ];
    let mut end = End::start(0.0);
    for course in odd {
        let leg = plan(&course, &end, 0);
        let now = leg.at(leg.seconds() / 2.0);
        assert!(now.at.is_finite() && now.bank.is_finite() && now.pitch.is_finite());
        end = leg.end();
        assert!(end.at.is_finite() && end.speed.is_finite());
    }
}

/// Seven minutes are planned in well under 50 ms; the limit here bears a debug build. The
/// quickest of a few runs counts: on a busy machine any one may have to wait.
#[test]
fn planning_is_quick() {
    let (_, course) = courses::all().swap_remove(3);
    assert!(course.loud.len() >= 4200);
    let took = (0..3)
        .map(|_| {
            let started = Instant::now();
            plan(&course, &End::start(0.0), 2);
            started.elapsed()
        })
        .min()
        .expect("three runs");
    let most = if cfg!(debug_assertions) { 1000 } else { 50 };
    assert!(took.as_millis() < most, "{took:?} for seven minutes");
}
