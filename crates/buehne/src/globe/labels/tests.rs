use glam::Quat;

use super::*;
use crate::view::Lens;

const STEP: f32 = 1.0;

fn told(props: &Props, labels: &Labels) -> f32 {
    props.groups()[labels.group].things()[0].told().y
}

#[test]
fn a_name_moves_back_when_its_place_is_no_longer_chosen() {
    let places = [Place {
        lat: 0.0,
        lon: -90.0,
        stations: 5,
        kind: Kind::Town,
        name_shape: 3.0,
    }];
    let view = View {
        at: Vec3::Z * RADIUS * 1.5,
        turned: Quat::IDENTITY,
        lens: Lens::even(0.6, 1.6),
    };
    let mut seen = Seen {
        places: &places,
        eye: Eye {
            lat: 0.0,
            lon: -90.0,
            height: 0.5,
        },
        view,
        pixels: vec2(1728.0, 1080.0),
        chosen: Some(0),
        cross: None,
    };
    let mut props = Props::default();
    let mut labels = Labels::new(&mut props);
    labels.step(&mut props, STEP, &seen);
    let chosen = told(&props, &labels);

    seen.chosen = None;
    labels.step(&mut props, STEP, &seen);
    let back = told(&props, &labels);
    assert!((chosen - AROUND - back).abs() < 1e-3, "{chosen} {back}");
}

fn place(lat: f32, lon: f32, stations: u32, kind: Kind) -> Place {
    Place {
        lat,
        lon,
        stations,
        kind,
        name_shape: 3.0,
    }
}

fn town(lat: f32, lon: f32, stations: u32) -> Place {
    place(lat, lon, stations, Kind::Town)
}

/// From a twentieth of a radius over lat 0, lon 0: a degree is some 600 pixels.
fn seen(places: &[Place]) -> Seen<'_> {
    let view = View {
        at: Vec3::X * RADIUS * 1.05,
        turned: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        lens: Lens::even(0.6, 1.6),
    };
    Seen {
        places,
        eye: Eye {
            lat: 0.0,
            lon: 0.0,
            height: 0.05,
        },
        view,
        pixels: vec2(1728.0, 1080.0),
        chosen: None,
        cross: None,
    }
}

/// The places named, and the ids their names go under.
fn named(places: &[Place]) -> (Vec<usize>, Vec<u32>) {
    let mut props = Props::default();
    let mut labels = Labels::new(&mut props);
    labels.step(&mut props, STEP, &seen(places));
    let fresh = labels.fresh();
    let mut names: Vec<usize> = fresh.iter().map(|n| n.place).collect();
    names.sort_unstable();
    (names, fresh.iter().map(|n| n.id).collect())
}

#[test]
fn names_do_not_overlap_and_the_busier_has_the_first_side() {
    let places = [town(0.0, 0.0, 3), town(0.01, 0.02, 30)];
    let seen = seen(&places);
    let names = written(&stepped(&seen), &seen);
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(apart(&names[0].2, &names[1].2), "{names:?}");
    let busier = names.iter().find(|n| n.0 == 1).unwrap();
    assert_eq!(busier.1, Side::Right);
}

#[test]
fn the_back_of_the_earth_has_no_names() {
    let places = [town(0.0, 180.0, 900), town(0.0, 0.0, 3)];
    assert_eq!(named(&places).0, [1]);
}

#[test]
fn many_names_each_under_its_own_id() {
    let places: Vec<Place> = (0..12)
        .map(|i| town((i / 4) as f32 * 0.4 - 0.4, (i % 4) as f32 * 0.8 - 1.2, 9))
        .collect();
    let (names, mut ids) = named(&places);
    assert_eq!(names.len(), 12);
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 12);
}

#[test]
fn a_written_name_keeps_its_place_against_a_slightly_busier_one() {
    let mut places = [town(0.0, 0.0, 10), town(0.0, 1.0, 5)];
    let mut props = Props::default();
    let mut labels = Labels::new(&mut props);
    labels.step(&mut props, STEP, &seen(&places[..1]));
    let first = |labels: &Labels, places: &[Place]| labels.in_sight(&seen(places))[0].0;
    places[1].stations = 12;
    assert_eq!(first(&labels, &places), 0);
    places[1].stations = 100;
    assert_eq!(first(&labels, &places), 1);
}

/// The names written for `seen`, each with its room.
fn written(labels: &Labels, seen: &Seen) -> Vec<(usize, Side, [Vec2; 2])> {
    let sight = labels.in_sight(seen);
    labels
        .slots
        .iter()
        .filter(|s| s.wanted)
        .filter_map(|s| {
            let place = s.place?;
            let pixel = sight.iter().find(|(i, _)| *i == place)?.1;
            let shape = seen.places[place].name_shape;
            let off = s.spot.gap(gap(seen, place));
            let room = name_box(s.spot.side, pixel, off, shape);
            Some((place, s.spot.side, room))
        })
        .collect()
}

/// Where the light of `place` is, in the picture or past its edge.
fn light(seen: &Seen, place: &Place) -> Vec2 {
    let out = way(place.lat, place.lon);
    let clip = seen.view.matrix() * (out * RADIUS).extend(1.0);
    (vec2(clip.x, -clip.y) / clip.w * 0.5 + 0.5) * seen.pixels
}

fn on_ring(seen: &Seen, area: &Place, room: [Vec2; 2]) -> bool {
    let ring = Ring {
        middle: light(seen, area),
        radius: area_size(area.stations, seen.eye.height),
    };
    !ring.clear_of(&room)
}

fn stepped(seen: &Seen) -> Labels {
    let mut props = Props::default();
    let mut labels = Labels::new(&mut props);
    labels.step(&mut props, STEP, seen);
    labels
}

/// The ring of an area is drawn with or without its name: the names go round it.
#[test]
fn no_name_lies_on_the_ring_of_an_area() {
    // A town just left of the area's middle: to the right its name would cross the ring.
    let places = [
        place(0.0, 0.0, 5000, Kind::Area),
        town(0.0, -0.2, 30),
        town(0.3, 0.0, 30),
    ];
    let seen = seen(&places);
    let labels = stepped(&seen);
    let names = written(&labels, &seen);
    assert_eq!(names.len(), 3, "{names:?}");
    for (i, _, room) in &names[..] {
        assert!(!on_ring(&seen, &places[0], *room), "{i} {names:?}");
    }
    let side = |i| names.iter().find(|n| n.0 == i).unwrap().1;
    assert_eq!((side(1), side(2)), (Side::Left, Side::Right));

    let ring = area_size(5000, 0.05);
    let area = labels.slots.iter().find(|s| s.place == Some(0)).unwrap();
    assert!(area.gap > ring, "{} {ring}", area.gap);
}

/// Its middle lies past the edge, a part of the ring does not.
#[test]
fn a_ring_at_the_edge_is_kept_free_too() {
    // So many stations: a wide ring.
    let places = [
        place(-0.93, 0.0, u32::MAX, Kind::Area),
        town(-0.82, -0.2, 30),
    ];
    let seen = seen(&places);
    let middle = light(&seen, &places[0]);
    assert!(middle.y > seen.pixels.y, "{middle}");
    let labels = stepped(&seen);
    let names = written(&labels, &seen);
    let town = names.iter().find(|n| n.0 == 1).expect("the town");
    assert!(!on_ring(&seen, &places[0], town.2), "{names:?}");
}

#[test]
fn a_name_stays_on_its_side_while_that_is_free() {
    let mut places = [place(0.0, 0.0, 5000, Kind::Area), town(0.0, -0.2, 30)];
    let mut props = Props::default();
    let mut labels = Labels::new(&mut props);
    labels.step(&mut props, STEP, &seen(&places));
    let side = |labels: &Labels| {
        labels
            .slots
            .iter()
            .find(|s| s.place == Some(1))
            .unwrap()
            .spot
            .side
    };
    assert_eq!(side(&labels), Side::Left);
    // The ring moves away: the right would be free again.
    places[0].lon = 1.0;
    labels.step(&mut props, STEP, &seen(&places));
    assert_eq!(side(&labels), Side::Left);
}

#[test]
fn the_place_under_the_cross_is_always_named() {
    // In the middle of a ring there is no side that keeps off it.
    let places = [place(0.0, 0.0, 5000, Kind::Area), town(0.0, 0.0, 3)];
    let mut seen = seen(&places);
    seen.cross = Some(1);
    let labels = stepped(&seen);
    assert!(written(&labels, &seen).iter().any(|n| n.0 == 1));
}

/// A stage may still be handed a picture of the globe before: never under an id of the
/// next one.
#[test]
fn the_next_globe_names_under_other_ids() {
    for made in 0..2 * TURNS {
        let apart = first_id(made).abs_diff(first_id(made + 1));
        assert!(apart >= SLOTS as u32, "{made}");
    }
}

#[test]
fn a_light_under_a_name_gets_none_of_its_own() {
    // Lights all around the busiest one: whatever side its name takes, it covers one.
    let around = [
        (0.0, 0.1),
        (0.0, -0.1),
        (0.04, 0.0),
        (-0.04, 0.0),
        (0.03, 0.1),
        (0.03, -0.1),
        (-0.03, 0.1),
        (-0.03, -0.1),
    ];
    let mut places = vec![town(0.0, 0.0, 30)];
    places.extend(around.map(|(lat, lon)| town(lat, lon, 3)));
    let mut seen = seen(&places);
    let named =
        |seen: &Seen| -> Vec<usize> { written(&stepped(seen), seen).iter().map(|n| n.0).collect() };
    // Its name stands to the right, over the first of them.
    assert!(!named(&seen).contains(&1), "{:?}", named(&seen));
    // Asked for, that one is named all the same.
    seen.cross = Some(1);
    assert!(named(&seen).contains(&1), "{:?}", named(&seen));
}

#[test]
fn a_name_takes_a_side_that_covers_no_light() {
    // To the right the busier one's name would lie over the other light.
    let places = [town(0.0, 0.0, 30), town(0.0, 0.1, 3)];
    let seen = seen(&places);
    let names = written(&stepped(&seen), &seen);
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn the_name_under_the_cross_keeps_off_the_chosen_one() {
    // A dozen pixels apart: no side at the usual distance is free.
    let places = [town(0.0, 0.0, 30), town(0.01, 0.02, 3)];
    let mut seen = seen(&places);
    (seen.chosen, seen.cross) = (Some(0), Some(1));
    let names = written(&stepped(&seen), &seen);
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(apart(&names[0].2, &names[1].2), "{names:?}");
}

/// The chosen place is served first also where the other comes first in the list: the name
/// under the crosshair is the one that goes farther out.
#[test]
fn the_chosen_name_goes_before_the_crosshair() {
    let places = [town(0.0, 0.0, 30), town(0.01, 0.02, 3)];
    let mut seen = seen(&places);
    (seen.chosen, seen.cross) = (Some(1), Some(0));
    let labels = stepped(&seen);
    let far = |place| {
        let slot = labels.slots.iter().find(|s| s.place == Some(place));
        slot.expect("a name").spot.far
    };
    assert!(far(1) == 0 && far(0) > 0, "{} {}", far(1), far(0));
}

#[test]
fn a_name_leaves_the_edge_of_the_picture() {
    // Right of it, the name would end past the picture.
    let places = [town(0.0, 1.33, 3)];
    let seen = seen(&places);
    let names = written(&stepped(&seen), &seen);
    let [least, most] = names[0].2;
    assert!(
        least.cmpge(Vec2::ZERO).all() && most.cmple(seen.pixels).all(),
        "{names:?}"
    );
}

/// The side of the name of `place` as the shader is told, and how strongly it shows.
fn drawn(props: &Props, labels: &Labels, place: usize) -> (f32, f32) {
    let of = |s: &Slot| s.place == Some(place);
    let at = labels.slots.iter().position(of).expect("a slot");
    let thing = &props.groups()[labels.group].things()[at];
    (thing.told_stuff().x, thing.told().w)
}

#[test]
fn a_name_fades_out_on_one_side_before_it_shows_on_the_other() {
    let mut places = [place(0.0, 5.0, 5000, Kind::Area), town(0.0, -0.2, 30)];
    let mut props = Props::default();
    let mut labels = Labels::new(&mut props);
    labels.step(&mut props, STEP, &seen(&places));
    let (right, left) = (f32::from(Side::Right as u8), f32::from(Side::Left as u8));
    assert_eq!(drawn(&props, &labels, 1), (right, 1.0));

    // The ring comes: the right is taken.
    places[0].lon = 0.0;
    let mut frames = Vec::new();
    for _ in 0..12 {
        labels.step(&mut props, 0.1, &seen(&places));
        frames.push(drawn(&props, &labels, 1));
    }
    for pair in frames.windows(2) {
        let [(side, show), (next, then)] = [pair[0], pair[1]];
        assert!((show - then).abs() < 0.5, "{frames:?}");
        assert!(side == next || then == 0.0, "{frames:?}");
    }
    assert!(frames[0].0 == right && frames[0].1 < 1.0, "{frames:?}");
    assert_eq!(frames[11], (left, 1.0), "{frames:?}");
}
