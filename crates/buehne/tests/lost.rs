//! A card that is lost: the engine goes on without a picture, and says so (`Gpu::lost`).

mod common;
#[allow(dead_code)]
#[path = "land/field.rs"]
mod field;
#[allow(dead_code)]
#[path = "water/pond.rs"]
mod pond;

use std::sync::Arc;

use common::gpu;
use field::{Field, plant};
use klang_buehne::glam::{Quat, Vec2, Vec3, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::land::{Form, Land};
use klang_buehne::mesh;
use klang_buehne::model::Model;
use klang_buehne::props::{Layer, Props};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, Cloud, Scene, Swarm};
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Change, Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};
use pond::{Pond, STILL, floor, thing};

const SIZE: [u32; 2] = [64, 48];
const FIGURE: &[u8] = include_bytes!("models/figure.glb");

/// Everything a scene can have but land.
fn full() -> Pond {
    let mut scene = Pond::new(vec![floor(-1.0, Vec3::ONE)], STILL);
    scene.clouds.push(Cloud {
        at: vec3(0.0, 1.0, -5.0),
        half: Vec3::ONE,
    });
    scene.swarms.push(Swarm {
        count: 64,
        body: Body::Light,
    });
    scene
}

fn meadow() -> Field {
    let level = |_: Vec2| 0.0;
    let grass = plant(Form::Grass, 0.8, 0.5);
    Field::new(Land::new(64.0, 1.0, level, vec![grass]))
}

/// A frame of `scene`, or why there is none.
fn shown(gpu: &Gpu, stage: &mut Stage, scene: &mut Pond) -> Result<Vec<Vec<u8>>, String> {
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    let view = View {
        at: vec3(0.0, 1.0, 0.0),
        turned: Quat::IDENTITY,
        lens: Lens::even(0.9, 1.3),
    };
    still(gpu, stage, &[view], SIZE, &now)
}

/// More things, a new group and a model: buffers made while drawing.
fn grow(props: &mut Props) {
    let block = thing(Vec3::ONE, vec3(0.0, 1.0, -5.0), Vec3::ONE);
    for _ in 0..50 {
        props.insert(0, block);
    }
    props.add(0, Layer::Solid, mesh::ball(6), vec![block]);
    let figure = Model::from_glb(FIGURE).unwrap_or_else(|why| panic!("{why}"));
    let group = props.add_model(0, Layer::Solid, Arc::new(figure), Vec::new());
    props.insert(group, block);
}

#[test]
fn a_lost_card_costs_the_picture_not_the_program() {
    let Some(gpu) = gpu() else { return };
    let mut scene = full();
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    shown(&gpu, &mut stage, &mut scene).expect("a picture");
    let ready = stage.loader(&gpu).load(&full());
    assert!(!gpu.lost());

    // From here on every order fails.
    gpu.device.on_uncaptured_error(Arc::new(|_| {}));
    gpu.device.destroy();
    assert!(shown(&gpu, &mut stage, &mut scene).is_err());
    assert!(gpu.lost(), "nobody is told");
    grow(&mut scene.props);
    assert!(shown(&gpu, &mut stage, &mut scene).is_err());

    // Loading beside it, a change, another quality, and the buffers given back.
    let loader = stage.loader(&gpu);
    let load = |scene: &(dyn Scene + Sync)| loader.load(scene).err();
    std::thread::scope(|s| {
        s.spawn(|| load(&full()));
        s.spawn(|| load(&meadow()));
    });
    stage.change(&gpu, ready.expect("loaded before"), Change::CALM);
    assert!(shown(&gpu, &mut stage, &mut scene).is_err());
    stage.refine(&gpu, Quality::LOW);
    stage.release(&gpu);
    assert!(shown(&gpu, &mut stage, &mut scene).is_err());
    stage.meter(&gpu);
    stage.spent(&gpu);
    let _ = Stage::new(&gpu, &meadow(), Quality::HIGH);
    gpu.finish();
}
