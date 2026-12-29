//! From one world to the next nothing pops and nothing breaks open: the coast against every
//! other world. Runs on any Vulkan driver (`common::gpu`).

mod common;

use common::{FRAME, gpu, riding};
use klang_buehne::glam::{Vec3, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::{Motion, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const SIZE: [u32; 2] = [160, 90];
/// Seconds ridden with each pair.
const SPAN: f32 = 30.0;
/// Seconds of the first song left when its end is watched; a skip comes after one.
const LEFT: f32 = 8.0;
const SKIP_AT: f32 = 1.0;
/// Steps before and after one that say how much is usual.
const NEAR: usize = 3;
/// Halvings of a suspicious step: then nothing moves far enough to be seen.
const HALVINGS: usize = 10;
/// Levels of 255 the whole picture has to change by at once to count: less is not seen.
const SEEN: f32 = 1.5;

/// How the next song comes: as the one before ends, or by a skip.
#[derive(Clone, Copy, Debug)]
enum Next {
    End,
    Skip,
}

struct Trip {
    ride: Ride,
    next: Next,
    time: f32,
}

impl Trip {
    fn new(from: Kind, to: Kind, next: Next) -> Self {
        let mut ride = riding(from, Motion::Full);
        ride.line.stops = [from, to, to]
            .into_iter()
            .zip(0..)
            .map(|(kind, key)| Stop {
                key,
                kind,
                dawn: Default::default(),
            })
            .collect();
        ride.line.left = Some(LEFT);
        Self {
            ride,
            next,
            time: 0.0,
        }
    }

    /// `seconds` further on; returns what a picture needs.
    fn on(&mut self, seconds: f32) -> Setting {
        self.time += seconds;
        if self.ride.line.current == Some(0) {
            let left = match self.next {
                Next::End => LEFT - self.time,
                Next::Skip => SKIP_AT - self.time,
            };
            let ends = matches!(self.next, Next::End);
            self.ride.line.left = Some(if ends { left.max(0.0) } else { LEFT });
            if left <= 0.0 {
                (self.ride.line.current, self.ride.line.left) = (Some(1), Some(200.0));
            }
        }
        self.ride.step(seconds, &Ear::default().sound)
    }

    fn picture(&mut self, gpu: &Gpu, stage: &mut Stage, seconds: f32) -> Vec<u8> {
        let mut setting = self.on(seconds);
        // Rain, spray and glints come and go by themselves.
        setting.sparks = 0;
        shoot(gpu, stage, &self.ride, &setting, SIZE)
    }
}

fn shoot(gpu: &Gpu, stage: &mut Stage, ride: &Ride, setting: &Setting, size: [u32; 2]) -> Vec<u8> {
    let now = Now {
        props: ride.props(),
        setting,
        sound: &Ear::default().sound,
        // The same film grain in every picture.
        time: 0.0,
    };
    let view = ride.view(size[0] as f32 / size[1] as f32);
    still(gpu, stage, &[view], size, &now)
        .expect("a picture")
        .remove(0)
}

/// The mean difference of two pictures.
fn change(a: &[u8], b: &[u8]) -> f32 {
    let sum: u32 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / a.len() as f32
}

/// Steps that change the picture far more than those around them.
fn suspects(changes: &[f32]) -> impl Iterator<Item = usize> + '_ {
    (NEAR..changes.len() - NEAR).filter(|&at| {
        let around = (at - NEAR..=at + NEAR).filter(|&i| i != at);
        let usual = around.map(|i| changes[i]).fold(0.0, f32::max);
        changes[at] > usual * 1.5 + SEEN
    })
}

/// The ride `frames` steps in and `into` seconds further.
fn ridden(from: Kind, to: Kind, next: Next, frames: usize, into: f32) -> Trip {
    let mut trip = Trip::new(from, to, next);
    for _ in 0..frames {
        trip.on(FRAME);
    }
    if into > 0.0 {
        trip.on(into);
    }
    trip
}

/// The pops of one ride: (second, by how much at once). A step that stands out is halved,
/// towards where it changes most: what moves changes the picture less each time, what pops
/// still all at once.
fn pops(gpu: &Gpu, from: Kind, to: Kind, next: Next) -> Vec<(f32, f32)> {
    let mut trip = Trip::new(from, to, next);
    let mut stage =
        Stage::new(gpu, &trip.ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    let mut last = trip.picture(gpu, &mut stage, 0.0);
    let mut changes = Vec::new();
    for _ in 0..(SPAN / FRAME) as usize {
        let now = trip.picture(gpu, &mut stage, FRAME);
        changes.push(change(&now, &last));
        last = now;
    }

    let mut found = Vec::new();
    for suspect in suspects(&changes) {
        let mut part_of = |into: f32| {
            let mut trip = ridden(from, to, next, suspect, into);
            trip.picture(gpu, &mut stage, 0.0)
        };
        let (mut low, mut wide) = (0.0, FRAME);
        let (mut a, mut b) = (part_of(0.0), part_of(FRAME));
        for _ in 0..HALVINGS {
            wide /= 2.0;
            let middle = part_of(low + wide);
            if change(&a, &middle) >= change(&middle, &b) {
                b = middle;
            } else {
                (a, low) = (middle, low + wide);
            }
        }
        let at_once = change(&a, &b);
        if at_once > SEEN {
            found.push((suspect as f32 * FRAME, at_once));
        }
    }
    found
}

fn nothing_pops(pairs: &[(Kind, Kind)]) {
    let Some(gpu) = gpu() else { return };
    let mut bad = Vec::new();
    for &(from, to) in pairs {
        for next in [Next::End, Next::Skip] {
            for (second, much) in pops(&gpu, from, to, next) {
                bad.push(format!(
                    "{from:?} to {to:?}, {next:?}: {much:.1} at {second:.2} s"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "the picture pops: {bad:#?}");
}

#[test]
fn nothing_pops_between_coast_and_city() {
    nothing_pops(&[(Kind::Coast, Kind::City), (Kind::City, Kind::Coast)]);
}

#[test]
fn nothing_pops_between_coast_and_mine() {
    nothing_pops(&[(Kind::Coast, Kind::Mine), (Kind::Mine, Kind::Coast)]);
}

#[test]
fn nothing_pops_between_coast_and_hole() {
    nothing_pops(&[(Kind::Coast, Kind::Hole), (Kind::Hole, Kind::Coast)]);
}

// ---- the quay ------------------------------------------------------------------------------

/// The picture the ground is looked at in.
const LOOKED: [u32; 2] = [320, 180];
/// Metres to the city's side of a border where the street must be whole.
const CITY_SIDE: [f32; 5] = [1.5, 3.0, 5.0, 7.5, 10.0];
/// Metres out from the track.
const OUT: [f32; 6] = [10.0, 14.0, 20.0, 28.0, 40.0, 60.0];
/// A border farther off than this is out of the window.
const IN_SIGHT: f32 = 60.0;
/// As `city.rs`.
const STREET: f32 = -7.0;

/// The street of the city stays whole up to the sea: where it lies, the sea changes
/// nothing of the picture. `city` is the side of the border the city lies on.
fn no_sea_under_the_city(from: Kind, to: Kind, city: f32) {
    let Some(gpu) = gpu() else { return };
    let mut trip = Trip::new(from, to, Next::Skip);
    let mut stage =
        Stage::new(&gpu, &trip.ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    let (mut looked, mut holes) = (0, Vec::new());
    for step in 0..(SPAN / FRAME) as usize {
        let mut setting = trip.on(FRAME);
        setting.sparks = 0;
        let near = setting.own[1].to_array();
        let Some(border) = near.into_iter().find(|b| b.abs() < IN_SIGHT) else {
            continue;
        };
        // Every few steps: the street's pieces are metres long.
        if step % 4 != 0 || setting.dry != 0 {
            continue;
        }
        let wet = shoot(&gpu, &mut stage, &trip.ride, &setting, LOOKED);
        setting.dry = u32::MAX;
        let dry = shoot(&gpu, &mut stage, &trip.ride, &setting, LOOKED);
        let view = trip.ride.view(LOOKED[0] as f32 / LOOKED[1] as f32);
        for off in CITY_SIDE {
            for out in OUT {
                let at = vec3(border + city * off, STREET, -out);
                let p = view.matrix().project_point3(at);
                if p.x.abs() > 0.8 || p.y.abs() > 0.6 {
                    continue;
                }
                looked += 1;
                let x = ((p.x * 0.5 + 0.5) * LOOKED[0] as f32) as usize;
                let y = ((0.5 - p.y * 0.5) * LOOKED[1] as f32) as usize;
                let i = (y * LOOKED[0] as usize + x) * 4;
                if change(&wet[i..i + 3], &dry[i..i + 3]) > SEEN * 4.0 {
                    holes.push((step as f32 * FRAME, off, out));
                }
            }
        }
    }
    assert!(looked > 100, "the ground was not looked at: {looked}");
    let first = &holes[..holes.len().min(8)];
    assert!(
        holes.is_empty(),
        "{} of {looked} spots show the sea: {first:?}",
        holes.len()
    );
}

#[test]
fn the_street_stays_whole_as_the_coast_comes() {
    no_sea_under_the_city(Kind::City, Kind::Coast, -1.0);
}

#[test]
fn the_street_stays_whole_as_the_coast_goes() {
    no_sea_under_the_city(Kind::Coast, Kind::City, 1.0);
}

/// How far the quay's wall reaches over the sea's side of its border, as `coast.rs`.
const QUAY: f32 = 4.0;
/// The wall's face looked at: metres down from the street and out from the track. What
/// sticks out below the street is seen against it further down.
const HIGHEST: f32 = 1.0;
const DEEPEST: f32 = 18.0;
const FARTHEST: f32 = 90.0;
/// The picture the face is looked at in: what sticks out is narrow.
const CLOSELY: [u32; 2] = [960, 540];
/// Where the wall is put: metres ahead of the train, in steps; and how far the city is
/// moved past it for other houses to stand there.
const WALLS: std::ops::Range<u32> = 12..100;
const WALL_STEP: f32 = 0.5;
const HOUSES_ON: [f32; 4] = [0.0, 90.0, 180.0, 270.0];
/// Pixels that differ between two pictures of the very same scene: the sifted tufts before
/// the wall are drawn in any order.
const NOISE: u32 = 4;

/// A ride in which the city's border with the coast is in sight, and which border.
fn at_the_quay() -> (Trip, Setting, usize) {
    let mut trip = Trip::new(Kind::City, Kind::Coast, Next::Skip);
    for _ in 0..(SPAN / FRAME) as usize {
        let setting = trip.on(FRAME);
        let borders = setting.own[1].to_array();
        let near = borders.iter().position(|b| (-IN_SIGHT..-10.0).contains(b));
        if let Some(border) = near {
            return (trip, setting, border);
        }
    }
    panic!("the coast never comes");
}

/// How many pixels of the wall's face at `x` differ.
fn differ_on_face(ride: &Ride, x: f32, a: &[u8], b: &[u8]) -> (u32, u32) {
    let aspect = CLOSELY[0] as f32 / CLOSELY[1] as f32;
    let back = ride.view(aspect).matrix().inverse();
    let (mut looked, mut differ) = (0, 0);
    for (i, (a, b)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        // Where the pixel's ray meets the plane of the face.
        let (px, py) = (i as u32 % CLOSELY[0], i as u32 / CLOSELY[0]);
        let px = (px as f32 + 0.5) / CLOSELY[0] as f32 * 2.0 - 1.0;
        let py = 1.0 - (py as f32 + 0.5) / CLOSELY[1] as f32 * 2.0;
        let [from, to] = [1.0, 0.5].map(|depth| back.project_point3(vec3(px, py, depth)));
        let way = to - from;
        let along = (x - from.x) / way.x;
        let at = from + way * along;
        // Only what the window shows of the face.
        let on_face = along > 0.0
            && (STREET - DEEPEST..STREET - HIGHEST).contains(&at.y)
            && (-FARTHEST..-8.0).contains(&at.z);
        if !on_face || px.abs() > 0.8 || py.abs() > 0.6 {
            continue;
        }
        looked += 1;
        differ += u32::from(change(&a[..3], &b[..3]) > SEEN * 4.0);
    }
    (looked, differ)
}

/// What sinks of the city by the sea does not stick out of the quay's wall: the wall's
/// face looks the same with the city's things taken away.
#[test]
fn nothing_of_the_city_sticks_out_of_the_quay() {
    let Some(gpu) = gpu() else { return };
    let (trip, mut setting, border) = at_the_quay();
    let mut stage =
        Stage::new(&gpu, &trip.ride, Quality::LOW).unwrap_or_else(|why| panic!("{why}"));
    // No light that a thing taken away would have shaded, and none that spills from it.
    setting.sun.colour = Vec3::ZERO;
    setting.lamps.clear();
    setting.bloom = 0.0;
    let (hidden, metres) = (setting.hidden, setting.own[0].x);
    let (mut looked, mut out) = (0, Vec::new());
    for (on, step) in HOUSES_ON
        .into_iter()
        .flat_map(|on| WALLS.map(move |s| (on, s)))
    {
        let face = -(step as f32) * WALL_STEP;
        setting.own[0].x = metres + on;
        setting.own[1][border] = face - QUAY;
        setting.hidden = hidden;
        let with = shoot(&gpu, &mut stage, &trip.ride, &setting, CLOSELY);
        setting.hidden = hidden | 1 << Kind::City.part();
        let without = shoot(&gpu, &mut stage, &trip.ride, &setting, CLOSELY);
        let (seen, differ) = differ_on_face(&trip.ride, face, &with, &without);
        looked += seen;
        if differ > NOISE {
            out.push((on, face, differ));
        }
    }
    assert!(looked > 1000, "the wall was not looked at: {looked}");
    let first = &out[..out.len().min(8)];
    assert!(
        out.is_empty(),
        "{} places of the wall show the city: {first:?}",
        out.len()
    );
}
