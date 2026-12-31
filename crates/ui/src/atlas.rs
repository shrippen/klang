//! What the globe item is told and what moves: the eye, the globe of the places, the
//! pictures on their way. Draws nothing (`stage/globe.rs` does).
//!
//! ```text
//!  places (JSON) ──► Order ──(pool: names measured, Globe built)──► post ──step()──► globe
//!  drag, zoom, fly ──► Camera ──step()──► eye ──► globe ──► names wanted ──► painted
//! ```

mod motion;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime};

use klang_buehne::glam::vec2;
use klang_buehne::globe::{Chosen, Globe, Kind, Named, Place};
use klang_buehne::picture::Picture;
use klang_buehne::props::Props;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use serde_json::Value;

pub(crate) use motion::{Camera, Motion};

/// A build goes to a thread of the pool.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Build>();
};

use crate::pictures::{Order, Pictures};
use crate::stage::Pacer;

/// Seconds the picture goes on after the last change: names fade, rings settle.
const SETTLE: f32 = 1.0;
/// Cells to a degree within which two places count as one spot.
const CELLS: f32 = 100.0;
const FIRST_STEP: f32 = 1.0 / 60.0;
const MAX_STEP: f32 = 0.1;

/// Every globe has its own number: a stage draws the things of one at a time.
static GLOBES: AtomicU64 = AtomicU64::new(1);

struct Built {
    number: u64,
    globe: Globe,
    ids: Vec<String>,
    names: Vec<String>,
    /// Of each, to fly to and to find twins.
    spots: Vec<Spot>,
    maps: Vec<(u32, Picture)>,
}

#[derive(Clone, Copy)]
struct Spot {
    lat: f32,
    lon: f32,
    kind: Kind,
}

impl Spot {
    /// The coordinates to 0.01 degrees: an area often lies on a town exactly.
    fn cell(self) -> (f32, f32) {
        ((self.lat * CELLS).round(), (self.lon * CELLS).round())
    }
}

#[derive(Default)]
struct Post {
    /// The number of the last build asked for.
    last: u64,
    built: Option<Built>,
}

fn lock(post: &Mutex<Post>) -> MutexGuard<'_, Post> {
    post.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A globe to be built on any thread: its places, their names still to be measured.
pub(crate) struct Build {
    post: Arc<Mutex<Post>>,
    number: u64,
    places: Vec<Place>,
    ids: Vec<String>,
    names: Vec<String>,
    /// The map's pictures, only for the first globe of an item.
    maps: Wanted,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wanted {
    Maps,
    Nothing,
}

impl Build {
    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    /// Width by height of the picture of the name of place `i`.
    pub(crate) fn shape(&mut self, i: usize, shape: f32) {
        if let Some(place) = self.places.get_mut(i) {
            place.name_shape = shape;
        }
    }

    /// Builds the globe (long work) and posts it, unless a later one was asked for.
    pub(crate) fn finish(self) {
        if lock(&self.post).last != self.number {
            return;
        }
        let maps = match self.maps {
            Wanted::Maps => Globe::pictures(),
            Wanted::Nothing => Vec::new(),
        };
        let spot = |p: &Place| Spot {
            lat: p.lat,
            lon: p.lon,
            kind: p.kind,
        };
        let spots = self.places.iter().map(spot).collect();
        let built = Built {
            spots,
            number: self.number,
            globe: Globe::new(self.places),
            ids: self.ids,
            names: self.names,
            maps,
        };
        let mut post = lock(&self.post);
        if post.last == built.number {
            post.built = Some(built);
        }
    }
}

fn number(value: &Value) -> f32 {
    value.as_f64().map_or(f32::NAN, |v| v as f32)
}

/// `[{id, name, kind: "town"|"area", lat, lon, stations}]`, as `KlangApp.places`. What has
/// no id is left out; broken coordinates the globe leaves out itself.
fn places(json: &str) -> (Vec<Place>, Vec<String>, Vec<String>) {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    let mut out = (Vec::new(), Vec::new(), Vec::new());
    for entry in value.as_array().into_iter().flatten() {
        let Some(id) = entry["id"].as_str() else {
            continue;
        };
        let kind = if entry["kind"] == "area" {
            Kind::Area
        } else {
            Kind::Town
        };
        out.0.push(Place {
            lat: number(&entry["lat"]),
            lon: number(&entry["lon"]),
            stations: entry["stations"].as_u64().unwrap_or(0) as u32,
            kind,
            name_shape: 1.0,
        });
        out.1.push(id.to_string());
        out.2
            .push(entry["name"].as_str().unwrap_or_default().to_string());
    }
    out
}

pub(crate) struct Atlas {
    pub(crate) camera: Camera,
    post: Arc<Mutex<Post>>,
    globe: Option<Globe>,
    /// What there is to draw without a globe.
    none: Props,
    /// Of the globe there is; 0 before the first.
    generation: u64,
    ids: Vec<String>,
    names: Vec<String>,
    spots: Vec<Spot>,
    pub(crate) pictures: Pictures,
    /// The ids of the map's pictures once taken: they outlive every globe.
    maps: Vec<u32>,
    naming: VecDeque<Named>,
    chosen: String,
    level: f32,
    playing: bool,
    pub(crate) ear: Ear,
    /// Width by height of the last picture.
    aspect: f32,
    beside: f32,
    settle: f32,
    dirty: bool,
    pub(crate) drawn: Option<(Instant, f32)>,
    pub(crate) pacer: Pacer,
    pub(crate) frames: u32,
    time: f32,
}

impl Default for Atlas {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            post: Arc::default(),
            globe: None,
            none: Props::default(),
            generation: 0,
            ids: Vec::new(),
            names: Vec::new(),
            spots: Vec::new(),
            pictures: Pictures::default(),
            maps: Vec::new(),
            naming: VecDeque::new(),
            chosen: String::new(),
            level: 0.0,
            playing: false,
            ear: Ear::default(),
            aspect: 16.0 / 9.0,
            beside: 0.0,
            settle: SETTLE,
            dirty: true,
            drawn: None,
            pacer: Pacer::default(),
            frames: 0,
            time: 0.0,
        }
    }
}

impl Atlas {
    /// The globe of `json`'s places is wanted.
    pub(crate) fn order(&mut self, json: &str) -> Build {
        let (places, ids, names) = places(json);
        let mut post = lock(&self.post);
        post.last = GLOBES.fetch_add(1, Ordering::Relaxed);
        post.built = None;
        let maps = if self.maps.is_empty() {
            Wanted::Maps
        } else {
            Wanted::Nothing
        };
        Build {
            post: Arc::clone(&self.post),
            number: post.last,
            places,
            ids,
            names,
            maps,
        }
    }

    /// Takes a globe that is done.
    pub(crate) fn take(&mut self) {
        let Some(built) = lock(&self.post).built.take() else {
            return;
        };
        for (id, map) in built.maps {
            self.pictures.order(id).post(map);
            self.maps.push(id);
        }
        // The old globe's names: the stage must not get them, nothing asks for them again.
        self.pictures.forget_all_but(&self.maps);
        self.globe = Some(built.globe);
        self.generation = built.number;
        self.ids = built.ids;
        self.names = built.names;
        self.spots = built.spots;
        self.naming.clear();
        self.touch();
    }

    /// A globe asked for is still being built.
    pub(crate) fn building(&self) -> bool {
        lock(&self.post).last != self.generation
    }

    pub(crate) fn globe(&self) -> Option<&Globe> {
        self.globe.as_ref()
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The globe's things; none before the first.
    pub(crate) fn props(&self) -> &Props {
        self.globe.as_ref().map_or(&self.none, Scene::props)
    }

    /// Width by height of the picture to come.
    pub(crate) fn frame(&mut self, aspect: f32) {
        self.aspect = aspect;
    }

    pub(crate) fn time(&self) -> f32 {
        self.time
    }

    /// Something changed that shows.
    pub(crate) fn touch(&mut self) {
        self.dirty = true;
        self.settle = SETTLE;
    }

    /// The place that is chosen ("" none), whether it sounds, and how loud just now.
    pub(crate) fn told(&mut self, chosen: &str, playing: bool, level: f32, motion: Motion) {
        if chosen != self.chosen || playing != self.playing || motion != self.camera.motion {
            self.touch();
        }
        self.chosen = chosen.to_string();
        self.playing = playing;
        self.level = level;
        self.camera.motion = motion;
    }

    /// The share of the picture's width that lies under a card at the right.
    pub(crate) fn beside(&mut self, share: f32) {
        if share != self.beside {
            self.touch();
        }
        self.beside = share;
    }

    /// The rings breathe: every frame differs.
    fn breathing(&self) -> bool {
        self.playing && self.camera.motion == Motion::Full
    }

    /// A picture taken now would differ from the last.
    pub(crate) fn due(&self) -> bool {
        self.dirty
            || self.settle > 0.0
            || self.camera.moving()
            || self.breathing()
            || !self.naming.is_empty()
    }

    pub(crate) fn pace(&self, since: Option<f32>) -> f32 {
        since.map_or(FIRST_STEP, |since| since.min(MAX_STEP))
    }

    /// Puts the eye and the chosen place into the globe.
    fn aim(&mut self) {
        let aspect = self.aspect;
        let Some(globe) = &mut self.globe else {
            return;
        };
        globe.frame(aspect, self.beside);
        globe.look(self.camera.eye());
        let level = match self.camera.motion {
            Motion::Full => self.level,
            Motion::Reduced => 0.0,
        };
        let place = self.ids.iter().position(|id| *id == self.chosen);
        globe.choose(place.map(|place| Chosen { place, level }));
    }

    /// Goes on by `seconds`; None without a globe.
    pub(crate) fn step(&mut self, seconds: f32, now: SystemTime) -> Option<Setting> {
        self.camera.step(seconds);
        self.settle = (self.settle - seconds).max(0.0);
        self.dirty = false;
        self.time += seconds;
        self.aim();
        let globe = self.globe.as_mut()?;
        globe.clock(now);
        let setting = globe.step(seconds, &self.ear.sound);
        self.naming.extend(globe.named());
        Some(setting)
    }

    /// The stage is new and has none of the names' pictures.
    pub(crate) fn rename(&mut self) {
        let Some(globe) = &self.globe else {
            return;
        };
        self.naming = globe.names().into();
        self.touch();
    }

    /// The next name to paint: its order and text.
    pub(crate) fn name(&mut self) -> Option<(Order, &str)> {
        let named = self.naming.pop_front()?;
        let order = self.pictures.order(named.id);
        let text = self.names.get(named.place).map_or("", String::as_str);
        Some((order, text))
    }

    fn id(&self, place: Option<usize>) -> &str {
        place
            .and_then(|i| self.ids.get(i))
            .map_or("", String::as_str)
    }

    /// The id of the place at `x`, `y` (0..1) of the last picture, "" none.
    pub(crate) fn place_at(&mut self, x: f32, y: f32, reach: f32) -> &str {
        self.aim();
        let found = self
            .globe
            .as_ref()
            .and_then(|g| g.place_at(vec2(x, y), reach));
        self.id(found.map(|i| self.town(i)))
    }

    /// The id of the place under the crosshair, "" none.
    pub(crate) fn under_cross(&mut self, reach: f32) -> &str {
        self.aim();
        let found = self.globe.as_ref().and_then(|g| g.under_cross(reach));
        self.id(found.map(|i| self.town(i)))
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.ids.iter().position(|other| other == id)
    }

    /// The place of the other kind on the same spot.
    fn other(&self, i: usize) -> Option<usize> {
        let own = *self.spots.get(i)?;
        self.spots
            .iter()
            .position(|s| s.kind != own.kind && s.cell() == own.cell())
    }

    /// Where a town and an area share a spot, the town is meant first.
    fn town(&self, i: usize) -> usize {
        match self.spots.get(i).map(|s| s.kind) {
            Some(Kind::Area) => self.other(i).unwrap_or(i),
            _ => i,
        }
    }

    /// The area that lies on the town `id`, or the town under the area, "" none.
    pub(crate) fn twin(&self, id: &str) -> &str {
        self.id(self.index(id).and_then(|i| self.other(i)))
    }

    /// Flies to the place of this id.
    pub(crate) fn fly(&mut self, id: &str) {
        let Some(&Spot { lat, lon, .. }) = self.index(id).and_then(|i| self.spots.get(i)) else {
            return;
        };
        self.camera.fly(lat, lon);
        self.touch();
    }

    /// Nothing is heard by the globe itself: the level says how loud.
    pub(crate) fn sound(&self) -> &Sound {
        &self.ear.sound
    }
}

#[cfg(test)]
mod tests;
