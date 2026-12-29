//! Which names are written: those of the busiest places in sight that have room, faded in
//! and out so that nothing jumps.
//!
//! ```text
//!  places in sight ──► by stations (those written already first) ──► light not under a name?
//!                                      a spot free of names and rings, in the picture if so
//!                                                                     └─► a slot, a fade
//!  another spot: faded out at the old one, then in at the new one
//! ```

use std::sync::atomic::{AtomicU32, Ordering};

use glam::{Affine3A, Vec2, Vec3, Vec4, vec2};

use super::{Eye, Kind, NAME_TALL, Place, RADIUS, area_size, build, way};
use crate::picture::IDS;
use crate::props::{Id, Layer, Props, Thing};
use crate::view::View;

/// Picture ids of names, after the map's six faces.
const FIRST_ID: u32 = 8;
const SLOTS: usize = 96;
/// Globes whose names go under ids of their own, in turn: a picture still on its way for
/// the globe before never shows on this one.
const TURNS: u32 = 4;
/// Globes made so far.
static MADE: AtomicU32 = AtomicU32::new(0);

/// The picture id of the first slot of the globe made after `made` others.
fn first_id(made: u32) -> u32 {
    FIRST_ID + made % TURNS * SLOTS as u32
}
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
/// Pixels of one step farther off its light, and the most steps a name asked for takes to
/// keep off the others.
const FARTHER: f32 = 0.6 * NAME_TALL;
const STEPS: u8 = 8;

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
    spot: Spot,
    /// Where it is to be: `spot` follows once the name has faded out there.
    next: Spot,
}

/// Where a name is written: its side, and how many steps farther off than usual.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Spot {
    side: Side,
    far: u8,
}

impl Spot {
    fn gap(self, usual: f32) -> f32 {
        usual + f32::from(self.far) * FARTHER
    }
}

pub(super) struct Labels {
    slots: [Slot; SLOTS],
    group: usize,
    fresh: Vec<Named>,
    /// The picture id of the first slot.
    first_id: u32,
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

fn within(point: Vec2, room: &[Vec2; 2]) -> bool {
    point.cmpge(room[0]).all() && point.cmple(room[1]).all()
}

/// A name looking for a spot.
struct Wish {
    pixel: Vec2,
    /// Its gap without a step farther off.
    usual: f32,
    shape: f32,
    /// Where it is written now.
    kept: Option<Spot>,
}

/// A spot and the room of the name there.
type Found = (Spot, [Vec2; 2]);

/// What of the picture is taken already.
struct Taken {
    pixels: Vec2,
    rings: Vec<Ring>,
    names: Vec<[Vec2; 2]>,
    /// Kept free around the lights of the places named.
    lights: Vec<[Vec2; 2]>,
    /// The lights of the weightiest places in sight: better not written over.
    weighty: Vec<Vec2>,
}

impl Taken {
    fn covers(&self, light: Vec2) -> bool {
        self.names.iter().any(|name| within(light, name))
    }

    /// The spot `far` steps off where the name is free of `rings` and what is taken: the
    /// first one inside the picture and over no weighty light, else as near to that as any.
    fn first(&self, wish: &Wish, far: u8, rings: &[Ring]) -> Option<Found> {
        let kept = wish.kept.filter(|k| k.far == far).map(|k| k.side);
        let rooms = kept.into_iter().chain(SIDES).map(|side| {
            let spot = Spot { side, far };
            let gap = spot.gap(wish.usual);
            (spot, name_box(side, wish.pixel, gap, wish.shape))
        });
        let free = rooms.filter(|(_, room)| {
            let mut taken = self.names.iter().chain(&self.lights);
            taken.all(|b| apart(room, b)) && rings.iter().all(|r| r.clear_of(room))
        });
        let mut second: Option<((bool, bool), Found)> = None;
        for (spot, room) in free {
            let inside = room[0].cmpge(Vec2::ZERO).all() && room[1].cmple(self.pixels).all();
            let hides = self.weighty.iter().any(|&light| within(light, &room));
            let worse = (!inside, hides);
            if worse == (false, false) {
                return Some((spot, room));
            }
            if second.is_none_or(|(least, _)| worse < least) {
                second = Some((worse, (spot, room)));
            }
        }
        second.map(|(_, found)| found)
    }

    /// For a name asked for that found no spot: across a ring rather than gone, then
    /// farther off, never over another.
    fn off(&self, wish: &Wish) -> Option<Found> {
        (0..=STEPS).find_map(|far| self.first(wish, far, &[]))
    }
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
            first_id: first_id(MADE.fetch_add(1, Ordering::Relaxed)),
        }
    }

    pub fn fresh(&mut self) -> Vec<Named> {
        std::mem::take(&mut self.fresh)
    }

    pub fn all(&self) -> Vec<Named> {
        let slots = self.slots.iter().zip(self.first_id..);
        slots
            .filter_map(|(slot, id)| slot.place.map(|place| Named { id, place }))
            .collect()
    }

    pub fn step(&mut self, props: &mut Props, seconds: f32, seen: &Seen) {
        let wanted = self.choose(seen);
        for slot in &mut self.slots {
            let found = wanted.iter().find(|w| slot.place == Some(w.0));
            slot.wanted = found.is_some();
            if let Some(&(_, spot)) = found {
                slot.next = spot;
            }
        }
        for &(place, spot) in &wanted {
            if self.slots.iter().any(|s| s.place == Some(place)) {
                continue;
            }
            let Some(at) = self.slots.iter().position(|s| !s.wanted && s.shown <= 0.0) else {
                break;
            };
            self.slots[at] = Slot {
                place: Some(place),
                wanted: true,
                spot,
                next: spot,
                ..Slot::default()
            };
            let id = self.first_id + at as u32;
            self.fresh.push(Named { id, place });
        }
        self.show(props, seconds, seen);
    }

    /// The places whose names have room and where, the busiest first.
    fn choose(&self, seen: &Seen) -> Vec<(usize, Spot)> {
        if seen.eye.height > FROM_HEIGHT {
            return Vec::new();
        }
        let in_sight = self.in_sight(seen);
        let weighty = in_sight.iter().take(2 * MOST).map(|&(_, pixel)| pixel);
        let mut taken = Taken {
            pixels: seen.pixels,
            rings: rings(seen),
            names: Vec::new(),
            lights: Vec::new(),
            weighty: weighty.collect(),
        };
        let mut wanted = Vec::new();
        for (i, pixel) in in_sight {
            // The chosen one and the one under the crosshair are named whatever lies there.
            let asked = seen.chosen == Some(i) || seen.cross == Some(i);
            if !asked && taken.covers(pixel) {
                continue;
            }
            let kept = self.slots.iter().find(|s| s.wanted && s.place == Some(i));
            let wish = Wish {
                pixel,
                usual: gap(seen, i),
                shape: seen.places[i].name_shape,
                kept: kept.map(|s| s.next),
            };
            let mut found = taken.first(&wish, 0, &taken.rings);
            if found.is_none() && asked {
                found = taken.off(&wish);
            }
            let Some((spot, room)) = found else {
                continue;
            };
            // The light itself must not be written over either, nor the chosen one's rings.
            let around = if seen.chosen == Some(i) {
                AROUND + 14.0
            } else {
                6.0
            };
            let light = [pixel - Vec2::splat(around), pixel + Vec2::splat(around)];
            taken.lights.push(light);
            taken.names.push(room);
            wanted.push((i, spot));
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
                (true, _) if seen.chosen == Some(i) => f32::INFINITY,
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
            let goal = f32::from(u8::from(slot.wanted && slot.spot == slot.next));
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
            // Gone from where it was: now it comes where it is to be.
            if slot.wanted && slot.shown <= 0.0 && slot.spot != slot.next {
                slot.spot = slot.next;
            }
            // Written anew when its fade, its spot or its distance changes: that of the chosen
            // one, and an area's with the height.
            let aside = slot.spot.gap(gap(seen, place));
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
                .seed((self.first_id + number as u32) as f32)
                // Where the name stands, for the shader.
                .metal(f32::from(slot.spot.side as u8))
                .home(home);
            props.set(id, thing);
        }
    }
}

const _: () = assert!(MOST < SLOTS);
const _: () = assert!(FIRST_ID + TURNS * SLOTS as u32 <= IDS);

#[cfg(test)]
mod tests;
