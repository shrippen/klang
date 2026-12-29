//! Which names are written: those of the busiest places in sight that have room, faded in
//! and out so that nothing jumps.
//!
//! ```text
//!  places in sight ──► by stations (those written already first) ──► free of each other?
//!                                                                     └─► a slot, a fade
//! ```

use glam::{Affine3A, Vec2, Vec3, Vec4, vec2};

use super::{Eye, Kind, NAME_TALL, Place, RADIUS, area_size, build, way};
use crate::props::{Id, Layer, Props, Thing};
use crate::view::View;

/// Picture ids of names, after the map's six faces.
const FIRST_ID: u32 = 8;
const SLOTS: usize = 96;
/// Names at once at most.
const MOST: usize = 60;
/// From this height down names come; above it lights alone.
const FROM_HEIGHT: f32 = 1.0;
const FADE_PER_SECOND: f32 = 4.0;
/// Pixels from a light's middle to its name, beside the light's own width.
const GAP: f32 = 9.0;
/// Pixels from an area's ring to its name.
const CLEAR: f32 = 3.0;
/// A name keeps its place against one with up to this share more stations.
const STAYS: f32 = 1.6;
/// The chosen place's name stands this many pixels farther off: outside its rings.
const AROUND: f32 = 26.0;

/// The name of `place` is to be the picture `id` (`Stage::picture`, `Picture::ink`).
#[derive(Clone, Copy, Debug)]
pub struct Named {
    pub id: u32,
    pub place: usize,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    place: Option<usize>,
    wanted: bool,
    shown: f32,
    /// As last written.
    gap: f32,
    side: Side,
}

pub(super) struct Labels {
    slots: [Slot; SLOTS],
    group: usize,
    fresh: Vec<Named>,
}

/// What the names are chosen from. `pixels`: of the picture, as one 1080 high.
pub(super) struct Seen<'a> {
    pub places: &'a [Place],
    pub eye: Eye,
    pub view: View,
    pub pixels: Vec2,
    pub chosen: Option<usize>,
    /// The place under the crosshair: named whatever lies there.
    pub cross: Option<usize>,
}

/// Where a name stands from its light, the first choice first.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Side {
    #[default]
    Right,
    Left,
    Above,
    Below,
    // The corners: right of the light and above it, and so on.
    RightAbove,
    RightBelow,
    LeftAbove,
    LeftBelow,
}

const SIDES: [Side; 8] = [
    Side::Right,
    Side::Left,
    Side::Above,
    Side::Below,
    Side::RightAbove,
    Side::RightBelow,
    Side::LeftAbove,
    Side::LeftBelow,
];
/// Of the gap a name in a corner stands off, each way: as far off the light as aside.
const CORNER: f32 = 0.7;

fn apart(a: &[Vec2; 2], b: &[Vec2; 2]) -> bool {
    a[0].cmpge(b[1]).any() || b[0].cmpge(a[1]).any()
}

/// The ring of an area: its middle and radius in pixels.
#[derive(Clone, Copy)]
struct Ring {
    middle: Vec2,
    radius: f32,
}

impl Ring {
    fn clear_of(&self, room: &[Vec2; 2]) -> bool {
        self.middle
            .clamp(room[0], room[1])
            .distance_squared(self.middle)
            >= self.radius.powi(2)
    }
}

/// The rings of the areas, drawn with or without a name: also of those whose middle lies
/// past the edge of the picture.
fn rings(seen: &Seen) -> Vec<Ring> {
    let matrix = seen.view.matrix();
    let picture = [Vec2::ZERO, seen.pixels];
    let areas = seen.places.iter().filter(|p| p.kind == Kind::Area);
    areas
        .filter_map(|place| {
            let out = way(place.lat, place.lon);
            if !place.somewhere() || out.dot((seen.view.at - out * RADIUS).normalize()) <= 0.0 {
                return None;
            }
            let clip = matrix * (out * RADIUS).extend(1.0);
            let ring = Ring {
                middle: (vec2(clip.x, -clip.y) / clip.w * 0.5 + 0.5) * seen.pixels,
                radius: area_size(place.stations, seen.eye.height),
            };
            (clip.w > 0.0 && !ring.clear_of(&picture)).then_some(ring)
        })
        .collect()
}

/// The room of a name `gap` pixels to `side` of the light at `pixel` (y downwards).
fn name_box(side: Side, pixel: Vec2, gap: f32, shape: f32) -> [Vec2; 2] {
    let size = vec2(NAME_TALL * shape, 0.6 * NAME_TALL);
    let least = match side {
        Side::Right => pixel + vec2(gap, -0.3 * NAME_TALL),
        Side::Left => pixel + vec2(-gap - size.x, -0.3 * NAME_TALL),
        Side::Above => pixel + vec2(-0.5 * size.x, -gap - size.y),
        Side::Below => pixel + vec2(-0.5 * size.x, gap),
        Side::RightAbove => pixel + vec2(CORNER * gap, -CORNER * gap - size.y),
        Side::RightBelow => pixel + vec2(CORNER * gap, CORNER * gap),
        Side::LeftAbove => pixel + vec2(-CORNER * gap - size.x, -CORNER * gap - size.y),
        Side::LeftBelow => pixel + vec2(-CORNER * gap - size.x, CORNER * gap),
    };
    [least, least + size]
}

fn hidden() -> Thing {
    Thing::new(Affine3A::ZERO, Vec3::ONE).kind(build::NAME)
}

/// Pixels of a picture 1080 high that the name of the place `i` stands off its light,
/// farther when it is the chosen one.
fn gap(seen: &Seen, i: usize) -> f32 {
    let place = &seen.places[i];
    let many = (1.0 + place.stations as f32).log2();
    let off = match place.kind {
        Kind::Town => GAP + 0.7 * many,
        // Outside its ring.
        Kind::Area => area_size(place.stations, seen.eye.height) + CLEAR,
    };
    let chosen = if seen.chosen == Some(i) { AROUND } else { 0.0 };
    off + chosen
}

impl Labels {
    pub fn new(props: &mut Props) -> Self {
        let things = vec![hidden(); SLOTS];
        Self {
            slots: [Slot::default(); SLOTS],
            group: props.add(0, Layer::Sheet, build::quad(), things),
            fresh: Vec::new(),
        }
    }

    pub fn fresh(&mut self) -> Vec<Named> {
        std::mem::take(&mut self.fresh)
    }

    pub fn all(&self) -> Vec<Named> {
        let slots = self.slots.iter().zip(FIRST_ID..);
        slots
            .filter_map(|(slot, id)| slot.place.map(|place| Named { id, place }))
            .collect()
    }

    pub fn step(&mut self, props: &mut Props, seconds: f32, seen: &Seen) {
        let wanted = self.choose(seen);
        for slot in &mut self.slots {
            let found = wanted.iter().find(|w| slot.place == Some(w.0));
            slot.wanted = found.is_some();
            if let Some(&(_, side)) = found
                && side != slot.side
            {
                // Written anew, on its other side.
                slot.side = side;
                slot.gap = f32::NAN;
            }
        }
        for &(place, side) in &wanted {
            if self.slots.iter().any(|s| s.place == Some(place)) {
                continue;
            }
            let Some(at) = self.slots.iter().position(|s| !s.wanted && s.shown <= 0.0) else {
                break;
            };
            self.slots[at] = Slot {
                place: Some(place),
                wanted: true,
                side,
                ..Slot::default()
            };
            let id = FIRST_ID + at as u32;
            self.fresh.push(Named { id, place });
        }
        self.show(props, seconds, seen);
    }

    /// The places whose names have room and on which side, the busiest first.
    fn choose(&self, seen: &Seen) -> Vec<(usize, Side)> {
        if seen.eye.height > FROM_HEIGHT {
            return Vec::new();
        }
        let rings = rings(seen);
        let mut boxes: Vec<[Vec2; 2]> = Vec::new();
        let mut wanted = Vec::new();
        for (i, pixel) in self.in_sight(seen) {
            // The chosen one and the one under the crosshair are named whatever lies there.
            let asked = seen.chosen == Some(i) || seen.cross == Some(i);
            let off = gap(seen, i);
            let shape = seen.places[i].name_shape;
            let free = |room: &[Vec2; 2], rings: &[Ring]| {
                boxes.iter().all(|b| apart(room, b)) && rings.iter().all(|r| r.clear_of(room))
            };
            let kept = self.slots.iter().find(|s| s.wanted && s.place == Some(i));
            let sides = kept.map(|s| s.side).into_iter().chain(SIDES);
            let rooms = sides.map(|side| (side, name_box(side, pixel, off, shape)));
            let mut found = rooms.clone().find(|(_, room)| free(room, &rings));
            if found.is_none() && asked {
                found = rooms
                    .clone()
                    .find(|(_, room)| free(room, &[]))
                    .or_else(|| rooms.clone().next());
            }
            let Some((side, room)) = found else {
                continue;
            };
            // The light itself must not be written over either, nor the chosen one's rings.
            let around = if seen.chosen == Some(i) {
                AROUND + 14.0
            } else {
                6.0
            };
            boxes.push([pixel - Vec2::splat(around), pixel + Vec2::splat(around)]);
            boxes.push(room);
            wanted.push((i, side));
            if wanted.len() == MOST {
                break;
            }
        }
        wanted
    }

    /// Places well inside the picture and their pixels, the weightiest first.
    fn in_sight(&self, seen: &Seen) -> Vec<(usize, Vec2)> {
        let matrix = seen.view.matrix();
        let written = |i: usize| self.slots.iter().any(|s| s.wanted && s.place == Some(i));

        let mut in_sight: Vec<(f32, usize, Vec2)> = Vec::new();
        for (i, place) in seen.places.iter().enumerate() {
            if !place.somewhere() {
                continue;
            }
            let out = way(place.lat, place.lon);
            // Over the horizon, and not so close to it that the name lies on the rim.
            if out.dot((seen.view.at - out * RADIUS).normalize()) < 0.25 {
                continue;
            }
            let clip = matrix * (out * RADIUS).extend(1.0);
            let at = vec2(clip.x, -clip.y) / clip.w;
            if clip.w <= 0.0 || at.abs().max_element() > 0.95 {
                continue;
            }
            let pixel = (at * 0.5 + 0.5) * seen.pixels;
            let asked = seen.chosen == Some(i) || seen.cross == Some(i);
            let weight = match (asked, written(i)) {
                (true, _) => f32::MAX,
                (_, true) => place.stations as f32 * STAYS,
                _ => place.stations as f32,
            };
            // An area's name is long and says little: it comes after the towns.
            let kind = if place.kind == Kind::Area && !asked {
                0.02
            } else {
                1.0
            };
            in_sight.push((weight * kind, i, pixel));
        }
        in_sight.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        in_sight.into_iter().map(|(_, i, at)| (i, at)).collect()
    }

    fn show(&mut self, props: &mut Props, seconds: f32, seen: &Seen) {
        for (number, slot) in self.slots.iter_mut().enumerate() {
            let goal = f32::from(u8::from(slot.wanted));
            let step = FADE_PER_SECOND * seconds;
            let before = slot.shown;
            slot.shown = goal.clamp(slot.shown - step, slot.shown + step);
            let Some(place) = slot.place else {
                continue;
            };
            let id = Id::new(self.group, number);
            if slot.shown <= 0.0 && !slot.wanted {
                props.set(id, hidden());
                slot.place = None;
                continue;
            }
            // Written anew when its fade, its side or its distance changes: that of the chosen
            // one, and an area's with the height.
            let aside = gap(seen, place);
            if before == slot.shown && before > 0.0 && slot.gap == aside {
                continue;
            }
            slot.gap = aside;
            let p = &seen.places[place];
            let out = way(p.lat, p.lon);
            let home = Vec4::new(
                p.name_shape,
                aside,
                f32::from(u8::from(p.kind == Kind::Area)),
                slot.shown,
            );
            let thing = Thing::new(Affine3A::from_translation(out * RADIUS), out)
                .kind(build::NAME)
                .seed((FIRST_ID + number as u32) as f32)
                // Where the name stands, for the shader.
                .metal(f32::from(slot.side as u8))
                .home(home);
            props.set(id, thing);
        }
    }
}

const _: () = assert!(MOST < SLOTS);

#[cfg(test)]
mod tests {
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
                Some((
                    place,
                    s.side,
                    name_box(s.side, pixel, gap(seen, place), shape),
                ))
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
        let places = [place(-0.86, 0.0, 5000, Kind::Area), town(-0.83, -0.2, 30)];
        let seen = seen(&places);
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
}
