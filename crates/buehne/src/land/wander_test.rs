use std::sync::atomic::AtomicUsize;

use glam::vec2;

use super::*;

const SIGHT: f32 = 900.0;
/// Heights a chunk asks for: its samples and the cross of the stencil around them.
const ASKED: usize = {
    let wide = EDGE + 2 * STENCIL as usize;
    wide * wide - 4 * (STENCIL * STENCIL) as usize
};

fn hills(at: Vec2) -> f32 {
    40.0 * (at.x * 0.011).sin() * (at.y * 0.007).cos() + 3.0 * (at.x * 0.13 + at.y * 0.09).sin()
}

fn counted() -> (Core, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let height = move |at| {
        count.fetch_add(1, Ordering::Relaxed);
        hills(at)
    };
    (Core::new(1.0, SIGHT, Box::new(height), Vec::new()), asked)
}

fn settle(core: &Core, head: Vec2) {
    core.follow(head);
    while core.work() {}
    assert!(core.settled());
}

/// Every sample of every window is there and as high as the function says.
fn check(core: &Core, head: Vec2) {
    for level in 0..core.levels() {
        let wanted: Vec<_> = window(core.middle(head, level))
            .map(|(key, _)| (level, key))
            .collect();
        for (&(_, key), chunk) in wanted.iter().zip(core.chunks(&wanted)) {
            let chunk = chunk.unwrap_or_else(|| panic!("{head}: level {level} {key} is missing"));
            for i in 0..EDGE * EDGE {
                let at = key * CHUNK + IVec2::new((i % EDGE) as i32, (i / EDGE) as i32);
                let want = hills(at.as_vec2() * core.size(level));
                assert_eq!(chunk.heights[i], want, "{head}: level {level} {key}");
            }
        }
    }
}

#[test]
fn the_levels_reach_as_far_as_asked() {
    for (sight, levels) in [(100.0, 1), (900.0, 3), (8000.0, 7), (100_000.0, 10)] {
        let core = Core::new(1.0, sight, Box::new(|_| 0.0), Vec::new());
        assert_eq!(core.levels(), levels, "{sight}");
        assert!(SEEN * core.size(levels - 1) >= sight);
        assert_eq!(core.sight(), sight);
    }
}

#[test]
fn a_long_drive_keeps_every_sample_true() {
    let (core, _) = counted();
    let mut head = vec2(3.0, -7.0);
    settle(&core, head);
    check(&core, head);
    // 20 km: ahead, aslant, back the way it came, across, and a jump of 50 km.
    let legs = [
        (vec2(1.0, 0.0), 6000.0),
        (vec2(0.6, -0.8), 5000.0),
        (vec2(-0.6, 0.8), 3000.0),
        (vec2(0.0, 1.0), 6000.0),
    ];
    for (way, long) in legs {
        let steps = (long / 43.0) as u32;
        for i in 0..steps {
            head += way * 43.0;
            settle(&core, head);
            if i % 40 == 0 {
                check(&core, head);
            }
        }
        check(&core, head);
    }
    head += vec2(-50_000.0, 20_000.0);
    settle(&core, head);
    check(&core, head);
}

#[test]
fn only_what_is_new_is_computed() {
    let (core, asked) = counted();
    settle(&core, Vec2::ZERO);
    let whole = core.levels() as usize * SLOTS * ASKED;
    assert_eq!(asked.load(Ordering::Relaxed), whole);

    // A chunk further at level 0 only (level 1's are twice as long): one column. There
    // and back.
    for head in [vec2(0.75 * CHUNK as f32, 0.0), Vec2::ZERO] {
        asked.store(0, Ordering::Relaxed);
        settle(&core, head);
        assert_eq!(asked.load(Ordering::Relaxed), ACROSS as usize * ASKED);
    }

    asked.store(0, Ordering::Relaxed);
    settle(&core, vec2(1.0, 1.0));
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}

#[test]
fn near_and_coarse_come_first() {
    let (core, _) = counted();
    core.follow(Vec2::ZERO);
    let top = core.levels() - 1;
    let mut state = core.lock();
    let mut order = Vec::new();
    while let Some((level, key)) = core.next_map(&mut state, i32::MAX) {
        state.busy[level as usize * SLOTS + slot(key)] = Some(key);
        order.push((level, key));
    }
    assert!(order[..SLOTS].iter().all(|&(level, _)| level == top));
    let near = (2 * NEAR_RING) * (2 * NEAR_RING);
    let next = &order[SLOTS..SLOTS + near as usize];
    assert!(next.iter().all(|&(level, _)| level == top - 1), "{next:?}");
}

#[test]
fn what_has_changed_is_computed_again() {
    let lift = Arc::new(AtomicUsize::new(0));
    let lifted = lift.clone();
    let height = move |at: Vec2| {
        let up = at.x > 100.0 && at.x < 140.0;
        hills(at)
            + if up {
                lifted.load(Ordering::Relaxed) as f32
            } else {
                0.0
            }
    };
    let core = Core::new(1.0, SIGHT, Box::new(height), Vec::new());
    settle(&core, Vec2::ZERO);
    let at = vec2(120.0, 8.0);
    let before = core.height(at);

    lift.store(10, Ordering::Relaxed);
    assert_eq!(core.height(at), before, "what was there stays");
    core.changed(vec2(100.0, -1e4), vec2(140.0, 1e4));
    assert!(!core.settled());
    assert_eq!(core.height(at), before, "until its successor is there");
    while core.work() {}
    assert!((core.height(at) - before - 10.0).abs() < 1e-3);
    assert_eq!(core.changes_since(0).1, 1);
}

#[test]
fn a_height_is_known_before_anything_is_computed() {
    let (core, _) = counted();
    let at = vec2(12.25, -3.75);
    let first = core.height(at);
    settle(&core, Vec2::ZERO);
    assert_eq!(core.height(at), first);
    // Far from the eye a coarser level answers.
    assert!((core.height(vec2(600.0, 0.0)) - hills(vec2(600.0, 0.0))).abs() < 1.0);
}
