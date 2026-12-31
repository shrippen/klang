//! The globe, drawn without a window. Runs on any Vulkan driver (`common::gpu`).

mod common;

use std::time::{Duration, UNIX_EPOCH};

use common::{FRAME, MOST, gpu, luminance, worst_swing};
use klang_buehne::globe::{Chosen, Eye, Globe, Kind, Place};
use klang_buehne::gpu::Gpu;
use klang_buehne::picture::{Picture, Refused};
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const SIZE: [u32; 2] = [320, 180];
/// 29 December 2026, 00:00 and 12:00 UTC: over Africa and Europe.
const MIDNIGHT: u64 = 1_798_502_400;
const NOON: u64 = MIDNIGHT + 12 * 3600;

struct Sight {
    globe: Globe,
    stage: Stage,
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

impl Sight {
    fn new(gpu: &Gpu, places: Vec<Place>) -> Self {
        let mut globe = Globe::new(places);
        globe.frame(SIZE[0] as f32 / SIZE[1] as f32, 0.0);
        let mut stage =
            Stage::new(gpu, &globe, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
        for (id, map) in Globe::pictures() {
            stage.picture(id, map).expect("room");
        }
        let mut sight = Self { globe, stage };
        // Until the map is on the card.
        while sight.stage.queued() > 0 {
            sight.shoot(gpu);
        }
        sight
    }

    fn clock(&mut self, unix: u64) {
        self.globe.clock(UNIX_EPOCH + Duration::from_secs(unix));
    }

    fn look(&mut self, lat: f32, lon: f32, height: f32) {
        self.globe.look(Eye { lat, lon, height });
    }

    fn shoot(&mut self, gpu: &Gpu) -> Vec<u8> {
        let ear = Ear::default();
        let setting = self.globe.step(FRAME, &ear.sound);
        let now = Now {
            props: self.globe.props(),
            setting: &setting,
            sound: &ear.sound,
            time: 0.0,
        };
        let view = self.globe.view();
        let mut pictures = still(gpu, &mut self.stage, &[view], SIZE, &now).expect("a picture");
        pictures.remove(0)
    }
}

/// The mean of the picture's middle, a fifth of it to each side.
fn middle(picture: &[u8]) -> f32 {
    let [wide, high] = SIZE.map(|n| n as usize);
    let rows = (high * 2 / 5..high * 3 / 5).map(|y| {
        let from = (y * wide + wide * 2 / 5) * 4;
        luminance(&picture[from..from + wide / 5 * 4])
    });
    rows.sum::<f32>() / (high / 5) as f32
}

/// How much two pictures differ, levels of 255 a byte on the mean.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / a.len() as f32
}

#[test]
fn the_day_side_is_lighter_than_the_night() {
    let Some(gpu) = gpu() else { return };
    let mut sight = Sight::new(&gpu, Vec::new());
    sight.look(10.0, 0.0, 2.0);
    sight.clock(NOON);
    let day = middle(&sight.shoot(&gpu));
    sight.clock(MIDNIGHT);
    let night = middle(&sight.shoot(&gpu));
    assert!(day > 2.0 * night && night > 0.0, "day {day}, night {night}");
}

/// The most any pixel is brighter in `lit` than in `dark`, per red, green and blue.
fn gained(dark: &[u8], lit: &[u8]) -> [u8; 3] {
    let pixels = dark.as_chunks::<4>().0.iter().zip(lit.as_chunks::<4>().0);
    pixels.fold([0; 3], |most, (a, b)| {
        [0, 1, 2].map(|c| most[c].max(b[c].saturating_sub(a[c])))
    })
}

/// A town is a warm light, an area a cool ring.
#[test]
fn a_town_and_an_area_shine_at_night() {
    let Some(gpu) = gpu() else { return };
    let seen = [Kind::Town, Kind::Area].map(|kind| {
        let mut dark = Sight::new(&gpu, Vec::new());
        let mut lit = Sight::new(&gpu, vec![place(10.0, 0.0, 200, kind)]);
        let [dark, lit] = [&mut dark, &mut lit].map(|sight| {
            sight.clock(MIDNIGHT);
            sight.look(10.0, 0.0, 1.0);
            sight.shoot(&gpu)
        });
        gained(&dark, &lit)
    });
    let [town, area] = seen;
    assert!(town[0] > 15 && town[0] > town[2], "{town:?}");
    assert!(area[2] > 15 && area[2] > area[0], "{area:?}");
}

/// Turning by even steps, across the date line and close by a pole, no step shows more
/// than the others.
#[test]
fn nothing_jumps_while_the_globe_turns() {
    let Some(gpu) = gpu() else { return };
    let places = (0..300).map(|i| {
        let i = i as f32;
        let lat = (i * 0.618).fract() * 170.0 - 85.0;
        let lon = (i * 0.381).fract() * 360.0 - 180.0;
        let kind = if i % 9.0 == 0.0 {
            Kind::Area
        } else {
            Kind::Town
        };
        place(lat, lon, 1 + (i as u32 % 40), kind)
    });
    let mut sight = Sight::new(&gpu, places.collect());
    sight.clock(NOON);
    for (lat, lon, height) in [(30.0, 179.0, 1.5), (-20.0, -1.0, 1.5), (87.0, 179.0, 1.2)] {
        let mut last: Option<Vec<u8>> = None;
        let mut steps = Vec::new();
        for i in 0..40 {
            sight.look(lat, lon + i as f32 * 0.05, height);
            let picture = sight.shoot(&gpu);
            if let Some(last) = &last {
                steps.push(apart(last, &picture));
            }
            last = Some(picture);
        }
        let mut sorted = steps.clone();
        sorted.sort_by(f32::total_cmp);
        let (usual, most) = (sorted[sorted.len() / 2], sorted[sorted.len() - 1]);
        assert!(most < 2.0 * usual + 0.05, "{lat} {lon}: {steps:?}");
    }
}

#[test]
fn the_rings_never_flash() {
    let Some(gpu) = gpu() else { return };
    let mut sight = Sight::new(&gpu, vec![place(50.0, 10.0, 900, Kind::Town)]);
    sight.clock(MIDNIGHT);
    sight.look(50.0, 10.0, 0.2);
    let mut seen = Vec::new();
    let mut pictures = Vec::new();
    for frame in 0..120 {
        // Full and nothing, four times a second.
        let level = f32::from(u8::from(frame % 15 < 7));
        sight.globe.choose(Some(Chosen { place: 0, level }));
        let picture = sight.shoot(&gpu);
        seen.push(middle(&picture));
        pictures.push(picture);
    }
    let swing = worst_swing(&seen);
    assert!(swing < MOST, "{swing}");
    // They do breathe.
    assert!(apart(&pictures[97], &pictures[105]) > 0.02);
}

/// The app builds its stage before the places are known.
#[test]
fn a_stage_takes_the_things_of_another_globe() {
    let Some(gpu) = gpu() else { return };
    let places = || vec![place(10.0, 0.0, 200, Kind::Town)];
    let mut fresh = Sight::new(&gpu, places());
    let mut renewed = Sight::new(&gpu, Vec::new());
    renewed.globe = Globe::new(places());
    renewed.globe.frame(SIZE[0] as f32 / SIZE[1] as f32, 0.0);
    renewed.stage.renew(&gpu, renewed.globe.props());
    let [fresh, renewed] = [&mut fresh, &mut renewed].map(|sight| {
        sight.clock(MIDNIGHT);
        sight.look(10.0, 0.0, 1.0);
        sight.shoot(&gpu)
    });
    // The town's light, at its strongest pixel.
    let off = gained(&renewed, &fresh);
    assert!(off.iter().all(|&c| c < 8), "{off:?}");
}

#[test]
fn a_stage_takes_fewer_things_and_none() {
    let Some(gpu) = gpu() else { return };
    let two = || {
        let other = place(20.0, 15.0, 200, Kind::Town);
        vec![place(10.0, 0.0, 200, Kind::Town), other]
    };
    for fewer in [two()[..1].to_vec(), Vec::new()] {
        let mut fresh = Sight::new(&gpu, fewer.clone());
        let mut renewed = Sight::new(&gpu, two());
        renewed.clock(MIDNIGHT);
        renewed.look(10.0, 0.0, 1.0);
        renewed.shoot(&gpu);
        renewed.globe = Globe::new(fewer.clone());
        renewed.globe.frame(SIZE[0] as f32 / SIZE[1] as f32, 0.0);
        renewed.stage.renew(&gpu, renewed.globe.props());
        let [fresh, renewed] = [&mut fresh, &mut renewed].map(|sight| {
            sight.clock(MIDNIGHT);
            sight.look(10.0, 0.0, 1.0);
            sight.shoot(&gpu)
        });
        let off = [gained(&renewed, &fresh), gained(&fresh, &renewed)];
        assert!(off.as_flattened().iter().all(|&c| c < 8), "{off:?}");
    }
}

/// The names of the things before are not those of the new ones: their room is free.
#[test]
fn renew_lets_go_of_the_letters() {
    let Some(gpu) = gpu() else { return };
    let mut sight = Sight::new(&gpu, Vec::new());
    let letters = || Picture::ink(8, 8, &[255; 64]).expect("letters");
    let mut id = 100;
    while sight.stage.picture(id, letters()).is_ok() {
        id += 1;
    }
    assert_eq!(sight.stage.picture(id, letters()), Err(Refused::Full));
    sight.stage.renew(&gpu, sight.globe.props());
    assert_eq!(sight.stage.picture(id, letters()), Ok(()));
}

/// How far right of the light of `lon` the name's picture brightens, on the mean, in pixels.
fn name_off(gpu: &Gpu, lon: f32) -> f32 {
    let mut sight = Sight::new(gpu, vec![place(10.0, lon, 1, Kind::Town)]);
    sight.clock(MIDNIGHT);
    sight.look(10.0, 0.0, 0.3);
    let bare = sight.shoot(gpu);
    let named = sight.globe.names();
    let letters = Picture::ink(96, 32, &[255; 96 * 32]).expect("letters");
    sight.stage.picture(named[0].id, letters).expect("room");
    // Until it is on the card and faded in.
    for _ in 0..30 {
        sight.shoot(gpu);
    }
    let lit = sight.shoot(gpu);
    let light = sight.globe.seen_at(10.0, lon).expect("in sight").x * SIZE[0] as f32;
    let pixels = bare.as_chunks::<4>().0.iter().zip(lit.as_chunks::<4>().0);
    let (mut sum, mut count) = (0.0, 0.0);
    for (i, (a, b)) in pixels.enumerate() {
        if b[0].saturating_sub(a[0]) > 40 {
            sum += (i % SIZE[0] as usize) as f32 - light;
            count += 1.0;
        }
    }
    assert!(count > 0.0, "no name");
    sum / count
}

/// The shader puts a name where its room was found: right of the light, at the edge left.
#[test]
fn a_name_is_drawn_on_its_side() {
    let Some(gpu) = gpu() else { return };
    let (middle, edge) = (name_off(&gpu, 0.0), name_off(&gpu, 9.4));
    assert!(middle > 4.0 && edge < -4.0, "{middle} {edge}");
}
