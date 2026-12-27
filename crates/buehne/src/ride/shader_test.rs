//! The ride's shader with more worlds than there are: stand-ins besides the real ones, each
//! with a sky of its own brightness, so a picture tells which of them it shows.

use std::borrow::Cow;

use glam::Vec4;

use super::*;
use crate::gpu::Gpu;
use crate::props::Props;
use crate::quality::Quality;
use crate::ride::Ride;
use crate::scene::{Scene, Setting};
use crate::sound::{Ear, Sound};
use crate::stage::{Now, Stage};
use crate::still::still;

/// As many as are planned.
const PLANNED: usize = 12;
const NAMES: [&str; 9] = ["w3", "w4", "w5", "w6", "w7", "w8", "w9", "w10", "w11"];
const SIZE: [u32; 2] = [240, 100];
/// No border there.
const NEVER: f32 = 1e6;

/// The ride, all around in world `only` of `PLANNED`.
struct Many {
    ride: Ride,
    code: String,
    only: usize,
}

impl Scene for Many {
    fn shader(&self) -> Cow<'static, str> {
        self.code.clone().into()
    }

    fn props(&self) -> &Props {
        self.ride.props()
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let mut setting = self.ride.step(seconds, sound);
        let layout = Layout::of(PLANNED);
        let mut mix = [0.0; PLANNED];
        mix[self.only] = 1.0;

        let line = setting.own[0];
        setting.own = [Vec4::ZERO; OWN];
        setting.own[0] = line;
        setting.own[1] = Vec4::splat(NEVER);
        layout.tell_mixes(&mut setting.own, &[mix; STRETCHES]);
        setting.own[layout.platforms] = Vec4::new(NEVER, NEVER, 0.0, 0.0);
        setting.own[layout.tint] = Vec4::ONE;
        setting.hidden = Kind::ALL.iter().fold(0, |bits, k| bits | 1 << k.part());
        setting
    }
}

/// A world with nothing but a green sky, brighter the higher its number.
fn stand_in(number: usize) -> Part {
    let name = NAMES[number - Kind::ALL.len()];
    let green = number as f32 * 0.02;
    let code = format!(
        "const {name}_wet = 0.;
fn {name}_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {{ return at; }}
fn {name}_sky(way: vec3f) -> vec3f {{ return vec3f(0., {green:?}, 0.); }}
fn {name}_glance(way: vec3f) -> vec3f {{ return vec3f(0.); }}
fn {name}_spark(g: Grain) -> vec3f {{ return vec3f(0.); }}
fn {name}_drift(s: Spark, g: Grain) -> Spark {{ return s; }}
"
    );
    // A test's few bytes, kept until it ends.
    Part {
        name,
        code: code.leak(),
    }
}

fn planned() -> String {
    let stand_ins = (Kind::ALL.len()..PLANNED).map(stand_in);
    let parts: Vec<Part> = Kind::ALL.map(part).into_iter().chain(stand_ins).collect();
    source(&parts)
}

/// The mean green of the picture.
fn green(gpu: &Gpu, only: usize) -> f32 {
    let mut many = Many {
        ride: Ride::default(),
        code: planned(),
        only,
    };
    let mut stage = Stage::new(gpu, &many, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = many.step(0.0, &sound);
    let now = Now {
        props: many.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    let view = many.ride.view(SIZE[0] as f32 / SIZE[1] as f32);
    let picture = still(gpu, &mut stage, &[view], SIZE, &now).expect("a picture");
    let sum: u32 = picture[0].chunks(4).map(|p| u32::from(p[1])).sum();
    sum as f32 / (SIZE[0] * SIZE[1]) as f32
}

#[test]
fn twelve_worlds_each_show_their_own() {
    let gpu = match Gpu::own() {
        Ok(gpu) => gpu,
        Err(_) if std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip") => return,
        Err(why) => panic!("no Vulkan: {why}"),
    };
    let seen: Vec<f32> = (Kind::ALL.len()..PLANNED)
        .map(|only| green(&gpu, only))
        .collect();
    assert!(
        seen.windows(2).all(|pair| pair[1] > pair[0] + 0.1),
        "not each its own sky: {seen:?}"
    );
}
