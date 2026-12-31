use super::*;

const PLACES: &str = r#"[
    {"id": "n", "name": "Nordhafen", "kind": "town", "lat": 54.0, "lon": 10.0, "stations": 12},
    {"id": "s", "name": "irgendwo in Südland", "kind": "area", "lat": 44.0, "lon": 3.0, "stations": 4},
    {"name": "no id"}
]"#;
const FRAME: f32 = 1.0 / 30.0;
const REACH: f32 = 24.0;

fn built(atlas: &mut Atlas, json: &str) {
    atlas.order(json).finish();
    atlas.take();
}

fn step(atlas: &mut Atlas) {
    atlas.step(FRAME, SystemTime::UNIX_EPOCH);
}

fn rest(atlas: &mut Atlas) -> bool {
    (0..600).any(|_| {
        step(atlas);
        while atlas.name().is_some() {}
        !atlas.due()
    })
}

#[test]
fn places_are_read_and_what_has_no_id_is_left_out() {
    let (places, ids, names) = places(PLACES);
    assert_eq!(ids, ["n", "s"]);
    assert_eq!(names[0], "Nordhafen");
    assert_eq!((places[0].kind, places[1].kind), (Kind::Town, Kind::Area));
    assert_eq!(self::places("{broken").1.len(), 0);
}

#[test]
fn a_flight_ends_over_the_place_and_it_is_under_the_cross() {
    let mut atlas = Atlas::default();
    assert_eq!(atlas.under_cross(REACH), "");
    built(&mut atlas, PLACES);
    step(&mut atlas);
    atlas.fly("n");
    assert!(atlas.camera.moving());
    assert!(rest(&mut atlas));
    assert_eq!(atlas.under_cross(REACH), "n");
    assert_eq!(atlas.place_at(0.5, 0.5, REACH), "n");
    assert_eq!(atlas.place_at(0.05, 0.05, REACH), "");
}

#[test]
fn an_overtaken_globe_is_dropped() {
    let mut atlas = Atlas::default();
    let old = atlas.order(PLACES);
    let new = atlas.order("[]");
    old.finish();
    atlas.take();
    assert!(atlas.globe().is_none() && atlas.building());
    new.finish();
    atlas.take();
    assert!(atlas.globe().is_some() && !atlas.building());
}

#[test]
fn a_new_stage_gets_the_names_again() {
    let mut atlas = Atlas::default();
    built(&mut atlas, PLACES);
    atlas.fly("n");
    assert!(rest(&mut atlas));
    assert!(atlas.name().is_none());
    atlas.rename();
    let again: Vec<String> =
        std::iter::from_fn(|| atlas.name().map(|(_, text)| text.to_string())).collect();
    assert!(again.contains(&"Nordhafen".to_string()), "{again:?}");
}

#[test]
fn only_a_sounding_place_keeps_the_picture_going() {
    let mut atlas = Atlas::default();
    built(&mut atlas, PLACES);
    assert!(rest(&mut atlas));
    atlas.told("n", true, 0.5, Motion::Full);
    assert!(!rest(&mut atlas));
    atlas.told("n", true, 0.5, Motion::Reduced);
    assert!(rest(&mut atlas));
    atlas.told("n", false, 0.5, Motion::Full);
    assert!(rest(&mut atlas));
}

#[test]
fn an_area_on_a_town_is_its_twin_and_the_town_is_under_the_cross() {
    let mut atlas = Atlas::default();
    built(
        &mut atlas,
        r#"[{"id": "a", "kind": "area", "lat": 54.001, "lon": 10.0, "stations": 900},
            {"id": "t", "kind": "town", "lat": 54.0, "lon": 10.004, "stations": 2},
            {"id": "far", "kind": "town", "lat": 54.2, "lon": 10.0, "stations": 2}]"#,
    );
    atlas.fly("a");
    assert!(rest(&mut atlas));
    assert_eq!(atlas.under_cross(REACH), "t");
    assert_eq!((atlas.twin("t"), atlas.twin("a")), ("a", "t"));
    assert_eq!(atlas.twin("far"), "");
}

/// Paints the names the globe asks for; the ids of the pictures that arrive.
fn painted(atlas: &mut Atlas) -> Vec<u32> {
    const SIZE: (u32, u32) = (256, 128);
    let cover = vec![9; (SIZE.0 * SIZE.1) as usize];
    for _ in 0..60 {
        step(atlas);
        while let Some((order, _)) = atlas.name() {
            order.ink(SIZE.0, SIZE.1, &cover);
        }
    }
    atlas
        .pictures
        .arrived()
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn a_new_globe_drops_the_old_names_and_keeps_the_map() {
    let mut atlas = Atlas::default();
    built(&mut atlas, PLACES);
    let maps: Vec<u32> = atlas
        .pictures
        .arrived()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    atlas.fly("n");
    let names = painted(&mut atlas);
    assert!(!maps.is_empty() && !names.is_empty());

    built(&mut atlas, PLACES);

    assert_eq!(atlas.pictures.again(&names).len(), 0);
    assert_eq!(atlas.pictures.again(&maps).len(), maps.len());
}

#[test]
fn a_card_beside_moves_the_globe_left() {
    let mut atlas = Atlas::default();
    built(&mut atlas, PLACES);
    atlas.fly("n");
    atlas.beside(0.4);
    assert!(rest(&mut atlas));
    // The middle of what stays free: (1 - 0.4) / 2.
    assert_eq!(atlas.place_at(0.3, 0.5, REACH), "n");
    assert_eq!(atlas.place_at(0.5, 0.5, REACH), "");
}
