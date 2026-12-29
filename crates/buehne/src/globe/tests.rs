use std::time::{Duration, UNIX_EPOCH};

use glam::vec2;

use super::*;

/// Pixels a finger may miss by, of a picture 1080 high.
const SLACK: f32 = 12.0;
const FRAME: f32 = 1.0 / 60.0;
/// The group of the towns' lights (`build::all`).
const TOWNS: usize = 4;

fn town(lat: f32, lon: f32) -> Place {
    Place {
        lat,
        lon,
        stations: 3,
        kind: Kind::Town,
        name_shape: 3.0,
    }
}

fn area(lat: f32, lon: f32) -> Place {
    Place {
        kind: Kind::Area,
        stations: 500,
        ..town(lat, lon)
    }
}

fn over(globe: &mut Globe, lat: f32, lon: f32, height: f32) {
    globe.look(Eye { lat, lon, height });
}

#[test]
fn a_way_leads_back_to_its_coordinates() {
    for lat in (-85..=85).step_by(17) {
        for lon in (-179..=180).step_by(29) {
            let v = way(lat as f32, lon as f32);
            let back = (v.y.asin().to_degrees(), (-v.z).atan2(v.x).to_degrees());
            assert!(
                (back.0 - lat as f32).abs() < 1e-3 && (back.1 - lon as f32).abs() < 1e-3,
                "{lat} {lon}: {back:?}"
            );
        }
    }
    assert!(way(0.0, 0.0).abs_diff_eq(Vec3::X, 1e-6));
    assert!(way(90.0, 0.0).abs_diff_eq(Vec3::Y, 1e-6));
    assert!(way(0.0, 90.0).abs_diff_eq(Vec3::NEG_Z, 1e-6));
}

#[test]
fn a_place_is_found_where_it_is_seen_up_to_the_date_line_and_the_poles() {
    let spots = [
        (0.0, 0.0),
        (52.5, 13.4),
        (-36.8, 174.8),
        (10.0, 180.0),
        (10.0, -179.99),
        (90.0, 0.0),
        (-90.0, 45.0),
    ];
    for (i, &(lat, lon)) in spots.iter().enumerate() {
        let mut globe = Globe::new(spots.iter().map(|&(a, b)| town(a, b)).collect());
        over(&mut globe, lat, lon, 0.5);
        let at = globe.seen_at(lat, lon).expect("in front");
        let found = globe.place_at(at, SLACK).expect("a place");
        // The two at the date line are all but one.
        let near = way(spots[found].0, spots[found].1).distance(way(lat, lon));
        assert!(near < 1e-3, "spot {i}: found {found}");
    }
}

#[test]
fn the_date_line_is_no_edge() {
    let mut globe = Globe::new(vec![town(0.0, 179.9)]);
    over(&mut globe, 0.0, -179.9, 0.3);
    let at = globe.seen_at(0.0, 179.9).expect("in front");
    // West of the middle, where one comes from in the east.
    assert!(at.x < 0.5 && at.x > 0.3, "{at}");
    assert_eq!(globe.place_at(at, SLACK), Some(0));
    over(&mut globe, 0.0, 180.0, 0.3);
    let lon = globe.eye.lon;
    over(&mut globe, 0.0, -180.0, 0.3);
    assert_eq!(lon, globe.eye.lon);
}

#[test]
fn the_back_of_the_earth_is_never_found() {
    // One right behind, one just past the horizon.
    let mut globe = Globe::new(vec![town(0.0, 180.0), town(0.0, 100.0)]);
    for height in [LOW, 0.5, HIGH] {
        over(&mut globe, 0.0, 0.0, height);
        assert_eq!(globe.under_cross(SLACK), None);
        for x in 0..=40 {
            for y in 0..=20 {
                let point = vec2(x as f32 / 40.0, y as f32 / 20.0);
                assert_eq!(globe.place_at(point, SLACK), None, "{height} {point}");
            }
        }
    }
}

#[test]
fn a_town_goes_before_the_area_around_it() {
    let mut globe = Globe::new(vec![area(50.0, 10.0), town(50.0, 10.0)]);
    over(&mut globe, 50.0, 10.0, 0.5);
    assert_eq!(globe.under_cross(SLACK), Some(1));
    let mut lone = Globe::new(vec![area(50.0, 10.0)]);
    over(&mut lone, 50.0, 10.0, 0.5);
    // An area is as wide as its ring: beyond a finger's reach.
    let pixels = lone.pixels();
    let off = area_size(500, 0.5) - 1.0;
    let at = lone.seen_at(50.0, 10.0).expect("in front") + vec2(off, 0.0) / pixels;
    assert!(off > 2.0);
    assert_eq!(lone.place_at(at, 2.0), Some(0));
}

#[test]
fn a_card_beside_the_globe_moves_the_crosshair_along() {
    let mut globe = Globe::new(vec![town(20.0, 20.0)]);
    globe.frame(1.6, 0.4);
    over(&mut globe, 20.0, 20.0, 1.0);
    let cross = globe.seen_at(20.0, 20.0).expect("in front");
    assert!((cross.x - 0.3).abs() < 0.01, "{cross}");
    assert_eq!(globe.under_cross(SLACK), Some(0));
}

#[test]
fn the_face_looked_at_comes_first_and_the_one_behind_last() {
    let mut globe = Globe::new(Vec::new());
    for (lat, lon) in [(0.0, 0.0), (20.0, 90.0), (-10.0, -90.0), (80.0, 30.0)] {
        over(&mut globe, lat, lon, 1.0);
        let out = way(lat, lon);
        let close = globe.close();
        let facing: Vec<f32> = close
            .iter()
            .map(|&id| map::FACE_WAYS[id as usize].dot(out))
            .collect();
        assert!(
            facing.is_sorted_by(|a, b| a >= b),
            "{lat} {lon}: {facing:?}"
        );
        assert_eq!(close.len(), map::FACES);
    }
}

#[test]
fn the_rings_breathe_and_do_not_jump() {
    let mut globe = Globe::new(vec![town(0.0, 0.0)]);
    let (mut most, mut before) = (0.0_f32, 0.0);
    for frame in 0..240 {
        // Full and nothing, four times a second.
        let level = f32::from(u8::from(frame % 15 < 7));
        globe.choose(Some(Chosen { place: 0, level }));
        globe.step(FRAME, &crate::sound::Ear::default().sound);
        most = most.max((globe.pulse - before).abs());
        before = globe.pulse;
    }
    assert!(most > 0.01 && most < 0.25, "{most}");
}

#[test]
fn a_place_that_is_not_there_cannot_be_chosen() {
    let mut globe = Globe::new(vec![town(0.0, 0.0)]);
    globe.choose(Some(Chosen {
        place: 1,
        level: 1.0,
    }));
    assert_eq!(globe.own()[2], Vec4::ZERO);
}

#[test]
fn the_clock_turns_day_to_night() {
    let mut globe = Globe::new(Vec::new());
    // 29 December 2026, noon and midnight UTC.
    for (unix, side) in [(1_798_545_600, 1.0), (1_798_502_400, -1.0)] {
        globe.clock(UNIX_EPOCH + Duration::from_secs(unix));
        assert!(globe.sun.dot(way(0.0, 0.0)) * side > 0.8);
    }
}

#[test]
fn a_broken_step_does_not_stay() {
    let mut globe = Globe::new(vec![town(0.0, 0.0)]);
    over(&mut globe, 0.0, 0.0, 0.3);
    let sound = crate::sound::Ear::default().sound;
    globe.choose(Some(Chosen {
        place: 0,
        level: f32::NAN,
    }));
    for seconds in [-1.0, f32::NAN, f32::INFINITY, FRAME] {
        globe.step(seconds, &sound);
    }
    globe.choose(Some(Chosen {
        place: 0,
        level: 0.5,
    }));
    globe.step(FRAME, &sound);
    assert!(
        globe.pulse.is_finite() && globe.pulse > 0.0,
        "{}",
        globe.pulse
    );
}

#[test]
fn a_place_nowhere_hides_no_name_and_shifts_no_index() {
    for (lat, lon) in [(f32::NAN, 0.0), (0.0, f32::INFINITY)] {
        let mut lost = town(lat, lon);
        lost.stations = 9999;
        let mut globe = Globe::new(vec![lost, town(0.0, 0.0)]);
        over(&mut globe, 0.0, 0.0, 0.3);
        globe.step(FRAME, &crate::sound::Ear::default().sound);
        let named: Vec<usize> = globe.named().iter().map(|n| n.place).collect();
        assert_eq!(named, [1], "{lat} {lon}");
        assert_eq!(globe.under_cross(SLACK), Some(1));
        globe.choose(Some(Chosen {
            place: 0,
            level: 1.0,
        }));
        assert_eq!(globe.own()[2], Vec4::ZERO);
    }
}

/// A new stage has none of the pictures: the app asks again for all.
#[test]
fn every_written_name_is_told_on_demand() {
    let mut globe = Globe::new(vec![town(0.0, 0.0), town(0.0, 5.0)]);
    over(&mut globe, 0.0, 2.0, 0.3);
    globe.step(FRAME, &crate::sound::Ear::default().sound);
    let mut first: Vec<(u32, usize)> = globe.named().iter().map(|n| (n.id, n.place)).collect();
    assert!(globe.named().is_empty() && first.len() == 2);
    let mut again: Vec<(u32, usize)> = globe.names().iter().map(|n| (n.id, n.place)).collect();
    first.sort_unstable();
    again.sort_unstable();
    assert_eq!(first, again);
}

#[test]
fn a_narrow_window_holds_the_whole_ball_from_high_up() {
    for (aspect, left) in [(0.5, 0.0), (0.7, 0.0), (1.2, 0.5)] {
        let mut globe = Globe::new(Vec::new());
        globe.frame(aspect, left);
        over(&mut globe, 0.0, 0.0, HIGH);
        // The rim: where a ray from the eye only touches the ball.
        let view = globe.view();
        let deep = (RADIUS / view.at.length()).acos();
        let out = view.at.normalize();
        let (right, up) = (view.turned * Vec3::X, view.turned * Vec3::Y);
        for turn in 0..36 {
            let around = (turn as f32 * 10.0).to_radians();
            let rim = out * deep.cos() + (right * around.cos() + up * around.sin()) * deep.sin();
            let clip = view.matrix() * (rim * RADIUS).extend(1.0);
            let at = vec2(clip.x, clip.y) / clip.w;
            assert!(at.abs().max_element() < 1.0, "{aspect} {left}: {at}");
        }
    }
}

#[test]
fn a_card_beside_it_as_wide_as_the_picture_leaves_a_lens() {
    for left in [1.0, -1.0, 3.0] {
        let mut globe = Globe::new(Vec::new());
        globe.frame(1.6, left);
        let lens = globe.view().lens;
        assert!(
            lens.up > 0.0 && lens.up < 20.0 && lens.right > lens.left,
            "{left}: {lens:?}"
        );
    }
}

#[test]
fn a_place_nowhere_has_no_light() {
    let lights = |places| Globe::new(places).props().groups()[TOWNS].things().len();
    assert_eq!(lights(vec![town(f32::NAN, 0.0), town(0.0, 0.0)]), 1);
}

/// In the middle of a ring there is no side that keeps off it: only the crosshair names
/// the town there.
#[test]
fn a_step_names_the_place_under_the_cross() {
    let places = vec![
        Place {
            stations: 5000,
            ..area(0.0, 0.0)
        },
        town(0.0, 0.0),
    ];
    let mut globe = Globe::new(places);
    over(&mut globe, 0.0, 0.0, 0.05);
    globe.step(FRAME, &crate::sound::Ear::default().sound);
    assert!(globe.named().iter().any(|n| n.place == 1));
}
