//! Which names are written: those of the busiest places in sight that have room, faded in
//! and out so that nothing jumps.
//!
//! ```text
//!  places in sight ──► by stations (those written already first) ──► free of each other?
//!                                                                     └─► a slot, a fade
//! ```

use glam::{Affine3A, Vec2, Vec3, Vec4, vec2};

use super::{Eye, Kind, NAME_TALL, Place, RADIUS, build, way};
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
        Kind::Area => GAP + 3.0 + 1.1 * many,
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

    pub fn step(&mut self, props: &mut Props, seconds: f32, seen: &Seen) {
        let wanted = self.choose(seen);
        for slot in &mut self.slots {
            slot.wanted = slot.place.is_some_and(|p| wanted.contains(&p));
        }
        for &place in &wanted {
            if self.slots.iter().any(|s| s.place == Some(place)) {
                continue;
            }
            let Some(at) = self.slots.iter().position(|s| !s.wanted && s.shown <= 0.0) else {
                break;
            };
            self.slots[at] = Slot {
                place: Some(place),
                wanted: true,
                ..Slot::default()
            };
            let id = FIRST_ID + at as u32;
            self.fresh.push(Named { id, place });
        }
        self.show(props, seconds, seen);
    }

    /// The places whose names have room, the busiest first.
    fn choose(&self, seen: &Seen) -> Vec<usize> {
        if seen.eye.height > FROM_HEIGHT {
            return Vec::new();
        }
        let mut boxes: Vec<[Vec2; 2]> = Vec::new();
        let mut wanted = Vec::new();
        for (i, pixel) in self.in_sight(seen) {
            let left = pixel + vec2(gap(seen, i), -0.3 * NAME_TALL);
            let size = vec2(NAME_TALL * seen.places[i].name_shape, 0.6 * NAME_TALL);
            let new = [left, left + size];
            let free = boxes
                .iter()
                .all(|b| new[0].cmpge(b[1]).any() || b[0].cmpge(new[1]).any());
            if !free {
                continue;
            }
            // The light itself must not be written over either, nor the chosen one's rings.
            let around = if seen.chosen == Some(i) {
                AROUND + 14.0
            } else {
                6.0
            };
            boxes.push([
                pixel - Vec2::splat(around),
                new[1].max(pixel + Vec2::splat(around)),
            ]);
            wanted.push(i);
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
            let weight = match (seen.chosen == Some(i), written(i)) {
                (true, _) => f32::MAX,
                (_, true) => place.stations as f32 * STAYS,
                _ => place.stations as f32,
            };
            // An area's name is long and says little: it comes after the towns.
            let kind = if place.kind == Kind::Area { 0.02 } else { 1.0 };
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
            // Written once; after that only a fade or the choice changes it.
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
}
