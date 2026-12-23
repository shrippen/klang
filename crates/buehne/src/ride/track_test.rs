use super::*;

const FRAME: f32 = 1.0 / 60.0;
const KINDS: [Kind; 3] = [Kind::City, Kind::Mine, Kind::Hole];

/// A queue of `n` songs, each in another world than the one before.
fn line(n: i32, current: i32, left: f32) -> Line {
    Line {
        stops: (0..n)
            .map(|key| Stop {
                key,
                kind: KINDS[key as usize % 3],
            })
            .collect(),
        current: Some(current),
        left: Some(left),
        running: true,
        again: false,
        bpm: Some(110.0),
    }
}

/// Plays `seconds` of the song; the picture never jumps on the way.
fn play(track: &mut Track, line: &mut Line, seconds: f32) {
    for _ in 0..(seconds / FRAME) as i32 {
        step(track, line);
    }
}

fn step(track: &mut Track, line: &mut Line) {
    let seen = |t: &Track| [-150.0, 0.0, 150.0].map(|x| (t.at + f64::from(x), t.weights(x)));
    if track.current.is_none() {
        track.go(line, 0.5, Motion::Full, 0.0);
    }
    let before = seen(track);
    track.go(line, 0.5, Motion::Full, FRAME);
    line.left = line.left.map(|l| (l - FRAME).max(0.0));
    for (at, weights) in before {
        let now = track.weights((at - track.at) as f32);
        let jump = now.distance(weights);
        assert!(
            jump < 0.08,
            "at {at} the world jumps by {jump}: {weights} {now}"
        );
        assert!(
            (now.element_sum() - 1.0).abs() < 0.01,
            "worlds add up to {now}"
        );
    }
}

#[test]
fn the_ride_begins_at_the_songs_platform() {
    // A song just begun, and one the person joins in the middle.
    for left in [200.0, 90.0] {
        let (mut track, mut line) = (Track::default(), line(4, 1, left));
        step(&mut track, &mut line);
        let platform = track.platforms[0].expect("a platform");
        assert_eq!((platform.key, platform.at), (1, track.at));
        assert!(track.weights(0.0).distance(Kind::Mine.only()) < 0.01);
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
    assert_eq!(track.platforms[0].map(|p| p.at), Some(track.at));
    assert!(!track.restless());
}

#[test]
fn a_song_ends_as_the_train_stops_at_the_next_platform() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 90.0));
    play(&mut track, &mut line, 89.9);
    let platform = track.platforms[0].expect("a platform");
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
        track.weights(0.0).y > 0.99,
        "not in the mine: {}",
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
        let platform = track.platforms[0].expect("a platform");
        assert_eq!(
            (platform.key, platform.at),
            (to, track.at),
            "{from} to {to}"
        );
        assert_eq!(track.at > start, to > from, "{from} to {to} the wrong way");
        let kind = KINDS[to as usize % 3];
        assert!(track.weights(0.0).distance(kind.only()) < 0.01);
        // The ride goes on from there without a jump.
        play(&mut track, &mut line, 30.0);
    }
}

#[test]
fn a_changed_queue_melts_the_world_ahead() {
    let (mut track, mut line) = (Track::default(), line(4, 0, 40.0));
    play(&mut track, &mut line, 30.0);
    assert_eq!(track.platforms[0].map(|p| p.key), Some(1));
    // Song 1 is taken off, song 2 is next: while the border is in sight.
    line.stops.remove(1);
    play(&mut track, &mut line, 5.0);
    assert_eq!(track.platforms[0].map(|p| p.key), Some(2));
    assert!(
        track.weights(60.0).distance(Kind::Hole.only()) < 0.05,
        "{}",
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
    assert!(track.weights(0.0).x > 0.99);
}

#[test]
fn the_song_again_is_a_platform_again() {
    let (mut track, mut line) = (Track::default(), line(1, 0, 40.0));
    line.again = true;
    play(&mut track, &mut line, 39.9);
    let platform = track.platforms[0].expect("a platform");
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
    assert!(track.weights(0.0).z > 0.99 && !track.restless());
}
