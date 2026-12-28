use super::*;
use crate::ride::world::Weights;

const FRAME: f32 = 1.0 / 60.0;
const KINDS: [Kind; 3] = [Kind::City, Kind::Mine, Kind::Hole];

/// A queue of `n` songs, each in another world than the one before.
fn line(n: i32, current: i32, left: f32) -> Line {
    Line {
        stops: (0..n)
            .map(|key| Stop {
                key,
                kind: KINDS[key as usize % 3],
                dawn: Default::default(),
            })
            .collect(),
        current: Some(current),
        left: Some(left),
        running: true,
        again: false,
        bpm: Some(110.0),
    }
}

/// How far two mixes of worlds are from each other.
fn apart(a: Weights, b: Weights) -> f32 {
    let squares = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b));
    squares.sum::<f32>().sqrt()
}

/// Plays `seconds` of the song; the picture never jumps on the way.
fn play(track: &mut Track, line: &mut Line, seconds: f32) {
    for _ in 0..(seconds / FRAME) as i32 {
        step(track, line);
    }
}

/// Places the picture is watched at, in metres from the train: all in sight.
const WATCHED: [f32; 9] = [-190.0, -150.0, -80.0, -20.0, 0.0, 40.0, 100.0, 150.0, 190.0];

/// The platforms in sight, seen from `at`.
fn in_sight(track: &Track, at: f64) -> Vec<Platform> {
    let all = track.platforms.iter().copied();
    all.filter(|p| (p.at - at).abs() < SIGHT).collect()
}

fn step(track: &mut Track, line: &mut Line) {
    if track.current.is_none() {
        track.go(line, 0.5, Motion::Full, 0.0);
    }
    let from = track.at;
    let before = WATCHED.map(|x| (from + f64::from(x), track.weights(x)));
    let laid = track.platforms.clone();
    let shown = in_sight(track, from);

    track.go(line, 0.5, Motion::Full, FRAME);
    line.left = line.left.map(|l| (l - FRAME).max(0.0));
    for (at, weights) in before {
        let now = track.weights((at - track.at) as f32);
        let jump = apart(now, weights);
        assert!(
            jump < 0.08,
            "{} m ahead the world jumps by {jump}: {weights:?} {now:?}",
            at - from
        );
        assert!(
            (now.iter().sum::<f32>() - 1.0).abs() < 0.01,
            "worlds add up to {now:?}"
        );
    }

    let has = |all: &[Platform], at: f64| all.iter().any(|p| p.at == at);
    for p in shown {
        assert!(
            has(&track.platforms, p.at),
            "platform {} m ahead is gone",
            p.at - from
        );
    }
    for p in in_sight(track, track.at) {
        assert!(
            has(&laid, p.at),
            "a platform pops up {} m ahead",
            p.at - from
        );
    }
}

#[test]
fn the_ride_begins_at_the_songs_platform() {
    // A song just begun, and one the person joins in the middle.
    for left in [200.0, 90.0] {
        let (mut track, mut line) = (Track::default(), line(4, 1, left));
        step(&mut track, &mut line);
        let platform = track.platforms()[0].expect("a platform");
        assert_eq!((platform.key, platform.at), (1, track.at));
        assert!(apart(track.weights(0.0), Kind::Mine.only()) < 0.01);
        play(&mut track, &mut line, 1.0);
        assert_eq!(track.speed, 0.0, "off at once");

        let mut before = track.speed;
        for _ in 0..(8.0 / FRAME) as i32 {
            step(&mut track, &mut line);
            assert!(
                (track.speed - before).abs() < 0.5,
                "a jolt to {}",
                track.speed
            );
            before = track.speed;
        }
        assert!(track.speed > 8.0, "still at {} m/s", track.speed);
    }
}

#[test]
fn paused_the_ride_waits_at_the_platform() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 90.0));
    line.running = false;
    play(&mut track, &mut line, 20.0);
    assert_eq!(track.platforms()[0].map(|p| p.at), Some(track.at));
    assert!(!track.restless());
}

#[test]
fn a_song_ends_as_the_train_stops_at_the_next_platform() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 90.0));
    play(&mut track, &mut line, 89.9);
    let platform = track.platforms()[0].expect("a platform");
    assert_eq!(platform.key, 1);
    assert!(
        (platform.at - track.at).abs() < 2.0,
        "{} m short",
        platform.at - track.at
    );

    (line.current, line.left) = (Some(1), Some(200.0));
    play(&mut track, &mut line, 1.5);
    assert!((track.at - platform.at).abs() < 0.01 && track.speed == 0.0);
    assert!(
        track.weights(0.0)[Kind::Mine as usize] > 0.99,
        "not in the mine: {:?}",
        track.weights(0.0)
    );
    play(&mut track, &mut line, 8.0);
    assert!(track.speed > 8.0, "still at {} m/s", track.speed);
}

#[test]
fn a_chosen_stop_is_reached_in_three_to_seven_seconds() {
    for (from, to) in [(0, 1), (0, 9), (9, 2), (3, 2)] {
        let (mut track, mut line) = (Track::default(), line(12, from, 200.0));
        play(&mut track, &mut line, 10.0);
        let start = track.at;
        (line.current, line.left) = (Some(to), Some(200.0));
        play(&mut track, &mut line, 2.5);
        assert!(track.speed.abs() > 5.0, "{from} to {to} does not move");
        let mut took = 2.5;
        while !matches!(track.going, Going::Halting { .. }) {
            step(&mut track, &mut line);
            took += FRAME;
            assert!(took < 7.0, "{from} to {to} is still on the way");
        }
        assert!(took > 3.0, "{from} to {to} takes only {took} s");
        let platform = track.platforms()[0].expect("a platform");
        assert_eq!(
            (platform.key, platform.at),
            (to, track.at),
            "{from} to {to}"
        );
        assert_eq!(track.at > start, to > from, "{from} to {to} the wrong way");
        let kind = KINDS[to as usize % 3];
        assert!(apart(track.weights(0.0), kind.only()) < 0.01);
        // The ride goes on from there without a jump.
        play(&mut track, &mut line, 30.0);
    }
}

#[test]
fn a_changed_queue_melts_the_world_ahead() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 40.0));
    play(&mut track, &mut line, 30.0);
    assert_eq!(track.platforms()[0].map(|p| p.key), Some(1));
    // Song 1 is taken off, song 2 is next: while the border is in sight.
    line.stops.remove(1);
    play(&mut track, &mut line, 5.0);
    assert_eq!(track.platforms()[0].map(|p| p.key), Some(2));
    assert!(
        apart(track.weights(60.0), Kind::Hole.only()) < 0.05,
        "{:?}",
        track.weights(60.0)
    );
}

#[test]
fn going_back_in_the_song_takes_the_train_back() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 40.0));
    play(&mut track, &mut line, 36.0);
    let near = track.at;
    line.left = Some(200.0);
    play(&mut track, &mut line, 8.0);
    assert!(track.at < near - 100.0);
    assert!(track.weights(0.0)[Kind::City as usize] > 0.99);
}

#[test]
fn the_song_again_is_a_platform_again() {
    let (mut track, mut line) = (Track::default(), line(1, 0, 40.0));
    line.again = true;
    play(&mut track, &mut line, 39.9);
    let platform = track.platforms()[0].expect("a platform");
    assert!((platform.at - track.at).abs() < 2.0);
    line.left = Some(200.0);
    play(&mut track, &mut line, 10.0);
    assert!(track.speed > 8.0 && track.at > platform.at);
}

#[test]
fn a_pause_comes_to_rest() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 200.0));
    play(&mut track, &mut line, 5.0);
    line.running = false;
    play(&mut track, &mut line, 6.0);
    assert!(!track.restless(), "at {} m/s", track.speed);
}

#[test]
fn reduced_motion_never_moves() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 20.0));
    for second in 0..120 {
        if second == 10 {
            line.current = Some(2);
        }
        track.go(&line, 0.5, Motion::Reduced, FRAME);
        assert_eq!((track.at, track.speed), (0.0, 0.0));
    }
    for _ in 0..300 {
        track.go(&line, 0.5, Motion::Reduced, FRAME);
    }
    assert!(track.weights(0.0)[Kind::Hole as usize] > 0.99 && !track.restless());
}

/// Even numbers from 0 to 1, the same on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, n: i32) -> i32 {
        ((self.roll() * n as f32) as i32).min(n - 1)
    }
}

const SONG: f32 = 200.0;
const SONGS: i32 = 12;

/// Another song is heard, as the player tells it.
fn hear(line: &mut Line, key: i32) {
    (line.current, line.left) = (Some(key.rem_euclid(SONGS)), Some(SONG));
}

/// Something the person does.
fn fumble(line: &mut Line, dice: &mut Dice) {
    let now = line.current.unwrap_or(0);
    match dice.below(6) {
        0 => hear(line, dice.below(SONGS)),
        1 | 2 => hear(line, now + 1),
        3 => hear(line, now - 1),
        4 => line.left = Some(dice.roll().powi(2) * SONG),
        _ => line.running = !line.running,
    }
}

/// Goes on for `seconds`; a song that is over is followed by the next.
fn ride_on(track: &mut Track, line: &mut Line, seconds: f32) {
    for _ in 0..(seconds / FRAME) as i32 {
        step(track, line);
        if line.running && line.left == Some(0.0) {
            hear(line, line.current.unwrap_or(0) + 1);
        }
    }
}

/// The platform the train stands at.
fn stands_at(track: &Track) -> Option<i32> {
    let all = in_sight(track, track.at);
    all.iter().find(|p| p.at == track.at).map(|p| p.key)
}

// Shown only when it fails: which one it was.
#[allow(clippy::print_stderr)]
#[test]
fn whatever_is_chosen_nothing_in_sight_jumps() {
    for seed in 0..60 {
        eprintln!("seed {seed}");
        let mut dice = Dice(seed * 7919 + 13);
        let (mut track, mut line) = (Track::default(), line(SONGS, dice.below(SONGS), SONG));
        line.left = Some(10.0 + dice.roll() * 60.0);
        ride_on(&mut track, &mut line, dice.roll() * 20.0);
        for _ in 0..12 {
            fumble(&mut line, &mut dice);
            // Often at once again, now and then after a while.
            ride_on(&mut track, &mut line, 0.05 + 12.0 * dice.roll().powi(3));
        }

        // Not the next one: its platform may be near already.
        let chosen = (line.current.unwrap_or(0) + 2 + dice.below(SONGS - 2)) % SONGS;
        line.running = true;
        // To a platform that is there and near the train only rolls out.
        let beside = track.platform_of(chosen);
        let near = beside.is_some_and(|p| (p.at - track.at).abs() < NEAR_STOP);
        let least = if near { 0.8 } else { 3.0 };
        hear(&mut line, chosen);
        let mut took = 0.0;
        while took == 0.0 || !matches!(track.going, Going::Halting { .. }) {
            step(&mut track, &mut line);
            took += FRAME;
        }
        assert_eq!(stands_at(&track), Some(chosen));
        assert!(
            (least..7.0).contains(&took),
            "it takes {took} s, not {least}"
        );

        // And the song after it, reached as this one ends.
        if chosen + 1 == SONGS {
            continue;
        }
        line.left = Some(30.0);
        play(&mut track, &mut line, 30.0);
        hear(&mut line, chosen + 1);
        play(&mut track, &mut line, 1.5);
        assert_eq!(stands_at(&track), line.current);
    }
}

#[test]
fn another_song_chosen_with_a_border_in_sight() {
    let (mut track, mut line) = (Track::default(), line(SONGS, 0, 60.0));
    play(&mut track, &mut line, 48.0);
    hear(&mut line, 5);
    play(&mut track, &mut line, 10.0);
}

#[test]
fn next_pressed_in_a_row_keeps_the_platform() {
    for apart in [0.3, 0.6, 1.0, 2.6] {
        let (mut track, mut line) = (Track::default(), line(SONGS, 0, SONG));
        play(&mut track, &mut line, 0.5);
        for key in 1..4 {
            hear(&mut line, key);
            play(&mut track, &mut line, apart);
        }
        play(&mut track, &mut line, 8.0);
    }
}

/// Rides on until the train stands at the chosen song's platform; no other of it is there.
fn comes_to(track: &mut Track, line: &mut Line, key: i32) {
    let twice = |t: &Track| t.platforms.iter().filter(|p| p.key == key).count() > 1;
    hear(line, key);
    for _ in 0..(8.0 / FRAME) as i32 {
        step(track, line);
        assert!(!twice(track), "two platforms of song {key}");
        if matches!(track.going, Going::Halting { .. }) {
            break;
        }
    }
    assert_eq!(stands_at(track), Some(key));
}

#[test]
fn a_platform_still_there_is_gone_to() {
    for wait in [0.3, 1.0, 2.0, 4.0] {
        // Back in the song, then on to the next: its platform lies ahead.
        let (mut track, mut now) = (Track::default(), line(SONGS, 0, 40.0));
        play(&mut track, &mut now, 36.0);
        now.left = Some(SONG);
        play(&mut track, &mut now, wait);
        comes_to(&mut track, &mut now, 1);

        // Back and at once on again: to where it came from.
        play(&mut track, &mut now, 3.0);
        hear(&mut now, 0);
        play(&mut track, &mut now, wait);
        comes_to(&mut track, &mut now, 1);
    }
}

#[test]
fn gone_back_in_the_song_no_platform_is_passed() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 40.0));
    play(&mut track, &mut line, 36.0);
    line.left = Some(200.0);
    for _ in 0..(199.9 / FRAME) as i32 {
        let from = track.at;
        step(&mut track, &mut line);
        let passed = in_sight(&track, from)
            .into_iter()
            .find(|p| p.key == 1 && p.at > from && p.at < track.at);
        assert!(
            passed.is_none(),
            "passes {passed:?} with {} s left",
            line.left.unwrap()
        );
    }
    let ahead = track
        .platforms
        .iter()
        .find(|p| p.key == 1)
        .map(|p| p.at - track.at);
    assert!(
        ahead.is_some_and(|x| x.abs() < 2.0),
        "{ahead:?} m from the platform"
    );
}

#[test]
fn a_long_step_ends_at_the_platform() {
    for long in [1.0, 10.0, 21.9, 60.0] {
        let (mut track, mut line) = (Track::default(), line(4, 0, 60.0));
        while line.left > Some(22.0) {
            step(&mut track, &mut line);
        }
        let platform = in_sight(&track, track.at + 150.0)
            .pop()
            .expect("a platform");
        track.go(&line, 0.5, Motion::Full, long);
        let past = track.at - platform.at;
        assert!(
            past < 0.01,
            "a step of {long} s ends {past} m behind the platform"
        );
    }
}

/// Two coasts come to follow each other when the person jumps: one morning glides into the
/// other over the border, nothing switches.
#[test]
fn one_coast_becomes_the_next_without_a_jump() {
    use crate::ride::world::Dawn;

    let mornings = [Dawn::Pastel, Dawn::Gold, Dawn::Clear];
    let mut line = line(3, 0, 200.0);
    for (stop, dawn) in line.stops.iter_mut().zip(mornings) {
        (stop.kind, stop.dawn) = (
            if dawn == Dawn::Gold {
                Kind::City
            } else {
                Kind::Coast
            },
            dawn,
        );
    }
    let mut track = Track::default();
    play(&mut track, &mut line, 3.0);
    assert_eq!(track.dawns(0.0), Dawn::Pastel.only());

    (line.current, line.left) = (Some(2), Some(200.0));
    let mut before = track.dawns(0.0);
    for _ in 0..(12.0 / FRAME) as i32 {
        step(&mut track, &mut line);
        let now = track.dawns(0.0);
        let jump = now
            .iter()
            .zip(before)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(
            jump < 0.08,
            "the morning jumps by {jump}: {before:?} {now:?}"
        );
        assert!((now.iter().sum::<f32>() - 1.0).abs() < 0.01, "{now:?}");
        before = now;
    }
    assert!(
        (before[Dawn::Clear as usize] - 1.0).abs() < 1e-3,
        "{before:?}"
    );
}
