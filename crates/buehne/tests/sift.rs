//! Sifted groups (`Props::sift`): what an eye cannot see is left out, and the picture is the
//! same. Runs on any Vulkan driver (`common::gpu`).

mod common;
#[path = "water/pond.rs"]
#[allow(dead_code)]
mod pond;

use std::borrow::Cow;

use common::{gpu, gpu_metered};
use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::Sun;
use klang_buehne::mesh::{self, Mesh};
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, OWN, Scene, Setting, Swarm};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [200, 100];

/// Blocks in a wide field, before and behind the eye and far to its sides. They are made
/// far below where they are seen: `bend` lifts them, and turns each round its own `hub`.
struct Field {
    props: Props,
    swarms: Vec<Swarm>,
}

const COUNT: usize = 2000;
/// How much `a_sifted_group_follows_its_mesh` makes each block larger.
const GROWN: f32 = 8.0;

/// Where block `i` of the field stands.
fn thing(i: usize) -> Thing {
    let (x, z) = ((i % 50) as f32 * 3.0 - 73.0, (i / 50) as f32 * 1.5 - 40.0);
    let size = Vec3::splat(0.4 + (i % 3) as f32 * 0.3);
    let by = Affine3A::from_scale_rotation_translation(
        size,
        Quat::from_rotation_y(i as f32),
        vec3(x, -9.0, z),
    );
    Thing::new(by, vec3(0.9, 0.5, 0.2))
}

impl Field {
    /// `mesh`'s first `count` blocks of the field.
    fn of(mesh: Mesh, count: usize, sifted: bool) -> Self {
        let mut props = Props::default();
        let things = (0..count).map(thing).collect();
        let group = props.add(0, Layer::Solid, mesh, things);
        if sifted {
            props.sift(group);
        }
        Self {
            props,
            swarms: Vec::new(),
        }
    }

    /// Just these things, each a block.
    fn with(things: Vec<Thing>, sifted: bool) -> Self {
        let mut field = Self::of(mesh::block(0.05), 0, sifted);
        for thing in things {
            field.props.insert(0, thing);
        }
        field
    }

    fn new(sifted: bool) -> Self {
        Self::of(mesh::block(0.05), COUNT, sifted)
    }
}

const SWARMING: &str = "
        fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
            return Grain(vec3f(0., 0., -7.), 0., vec3f(0.), 1e9, vec3f(0.), 0u);
        }
        fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain { return g; }
        fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.2, vec3f(3.), 1., 0.); }
";

impl Scene for Field {
    fn shader(&self) -> Cow<'static, str> {
        let mut shader = String::from(
            "
        fn bend(at: vec3f, c: Corner) -> vec3f {
            let off = at - c.hub;
            return c.hub + vec3f(off.z, off.y, -off.x) + vec3f(0., 6.5, 0.);
        }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb, .8, 0., p.tint.rgb * .5, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
        fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        ",
        );
        // The swarms' types exist only in a scene that has swarms.
        if !self.swarms.is_empty() {
            shader.push_str(SWARMING);
        }
        shader.into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: vec3(0.3, 1.0, 0.2).normalize(),
                colour: Vec3::ONE,
                beams: 0.0,
                about: vec3(0.0, 0.0, -10.0),
                radius: 30.0,
            },
            sky: Vec3::splat(0.2),
            ground: Vec3::splat(0.1),
            lamps: Vec::new(),
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
            air: Air {
                haze: Haze {
                    colour: Vec3::ZERO,
                    density: 0.0,
                    height: 10.0,
                },
                ..Default::default()
            },
        }
    }
}

/// What a field's frame is made of.
fn moment(field: &mut Field) -> (Setting, Sound) {
    let sound = Ear::default().sound;
    (field.step(0.0, &sound), sound)
}

fn now<'a>(field: &'a Field, setting: &'a Setting, sound: &'a Sound) -> Now<'a> {
    Now {
        props: &field.props,
        setting,
        sound,
        time: 0.0,
    }
}

fn staged(gpu: &Gpu, field: &Field) -> Stage {
    Stage::new(gpu, field, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"))
}

/// The picture of each view as `stage` draws the field now.
fn shot(gpu: &Gpu, stage: &mut Stage, field: &mut Field, views: &[View]) -> Vec<Vec<u8>> {
    let (setting, sound) = moment(field);
    let now = now(field, &setting, &sound);
    still(gpu, stage, views, SIZE, &now).expect("a picture")
}

/// The pictures of a stage built for this field.
fn shoot(gpu: &Gpu, mut field: Field, views: &[View]) -> Vec<Vec<u8>> {
    let mut stage = staged(gpu, &field);
    shot(gpu, &mut stage, &mut field, views)
}

/// Values of two pictures that are further apart than the grain.
fn off(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 2).count()
}

fn look(turn: f32) -> View {
    View {
        at: Vec3::ZERO,
        turned: Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.2),
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

#[test]
fn a_sifted_group_looks_the_same_from_any_side() {
    let Some(gpu) = gpu() else { return };
    for turn in [0.0, 1.2, 2.9, -1.9] {
        let all = shoot(&gpu, Field::new(false), &[look(turn)]);
        let kept = shoot(&gpu, Field::new(true), &[look(turn)]);
        let off = off(&all[0], &kept[0]);
        assert!(off == 0, "turned {turn}: {off} values differ");
        assert!(all[0].iter().step_by(4).any(|&r| r > 40), "nothing seen");
    }
}

/// Each eye keeps its own: two that look apart miss nothing.
#[test]
fn each_eye_keeps_what_it_sees() {
    let Some(gpu) = gpu() else { return };
    let views = [look(1.2), look(-1.2)];
    let all = shoot(&gpu, Field::new(false), &views);
    let kept = shoot(&gpu, Field::new(true), &views);
    for (eye, (a, b)) in all.iter().zip(&kept).enumerate() {
        let off = off(a, b);
        assert!(off == 0, "eye {eye}: {off} values differ");
    }
}

/// A mesh put together beside its origin has its `hub` there: `bend` turns it round that,
/// and the sifting has to ask `bend` with the same.
#[test]
fn a_mesh_beside_its_origin_is_seen() {
    let Some(gpu) = gpu() else { return };
    let beside = |sifted| {
        let mut mesh = Mesh::default();
        let by = Affine3A::from_translation(vec3(6.0, 0.0, 0.0));
        mesh.join(&mesh::block(0.05), by, Vec3::ONE);
        Field::of(mesh, COUNT, sifted)
    };
    for turn in [0.0, 1.2, 2.9, -1.9] {
        let all = shoot(&gpu, beside(false), &[look(turn)]);
        let kept = shoot(&gpu, beside(true), &[look(turn)]);
        let off = off(&all[0], &kept[0]);
        assert!(off == 0, "turned {turn}: {off} values differ");
    }
}

/// What goes is gone, what comes is seen, also when the group outgrows its buffer.
#[test]
fn a_sifted_group_follows_its_things() {
    let Some(gpu) = gpu() else { return };
    let view = [look(0.0)];
    let mut field = Field::of(mesh::block(0.05), COUNT / 2, true);
    let mut stage = staged(&gpu, &field);
    let mut check = |field: &mut Field, count: usize, what: &str| {
        let kept = shot(&gpu, &mut stage, field, &view);
        let all = shoot(&gpu, Field::of(mesh::block(0.05), count, false), &view);
        let off = off(&all[0], &kept[0]);
        assert!(off == 0, "{what}: {off} values differ");
    };
    check(&mut field, COUNT / 2, "at first");

    for i in COUNT / 2..COUNT * 2 {
        field.props.insert(0, thing(i));
    }
    check(&mut field, COUNT * 2, "grown");

    for i in (COUNT / 4..COUNT * 2).rev() {
        field.props.remove(Id::new(0, i));
    }
    check(&mut field, COUNT / 4, "shrunk");
}

/// Two frames in one submit: the second's things do not change what the first shows.
#[test]
fn two_draws_before_a_submit_keep_their_own_things() {
    let Some(gpu) = gpu() else { return };
    let mut field = Field::new(true);
    let mut stage = staged(&gpu, &field);
    let view = look(0.0);
    let alone = shot(&gpu, &mut stage, &mut field, &[view]);

    let extent = wgpu::Extent3d {
        width: SIZE[0],
        height: SIZE[1],
        depth_or_array_layers: 1,
    };
    let targets: [_; 2] = std::array::from_fn(|_| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    });
    let row = (SIZE[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let out = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * SIZE[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut orders = gpu.device.create_command_encoder(&Default::default());
    for (i, target) in targets.iter().enumerate() {
        if i == 1 {
            for gone in (5..COUNT).rev() {
                field.props.remove(Id::new(0, gone));
            }
        }
        let (setting, sound) = moment(&mut field);
        let shots = [Shot {
            view,
            target: &target.create_view(&Default::default()),
            size: SIZE,
        }];
        stage.draw(&gpu, &mut orders, &shots, &now(&field, &setting, &sound));
    }
    orders.copy_texture_to_buffer(
        targets[0].as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        extent,
    );
    gpu.queue.submit([orders.finish()]);
    stage.sent(&gpu);

    out.map_async(wgpu::MapMode::Read, .., |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the card");
    let mapped = out.get_mapped_range(..).expect("the picture");
    let first: Vec<u8> = mapped
        .chunks_exact(row as usize)
        .flat_map(|line| line[..SIZE[0] as usize * 4].to_vec())
        .collect();
    let off = off(&alone[0], &first);
    assert!(off == 0, "{off} values differ");
}

/// Both bring a compute shader into the scene's one module.
#[test]
fn a_scene_may_have_swarms_and_sifted_groups() {
    let Some(gpu) = gpu() else { return };
    let mut field = Field::new(true);
    field.swarms = vec![Swarm {
        count: 4,
        body: Body::Light,
    }];
    staged(&gpu, &field);
}

/// The card works fewer corners: without the counts of runs there is nothing to compare.
#[test]
fn what_is_left_out_costs_no_corners() {
    let Some(gpu) = gpu_metered() else { return };
    let runs = |sifted| {
        let mut field = Field::new(sifted);
        let mut stage = staged(&gpu, &field);
        stage.meter(&gpu);
        shot(&gpu, &mut stage, &mut field, &[look(0.0)]);
        stage.spent(&gpu).runs.map(|[vertex, _]| vertex)
    };
    let (Some(all), Some(kept)) = (runs(false), runs(true)) else {
        return;
    };
    assert!(kept * 2 < all, "{kept} corners of {all}");
}

/// Thin things such as grass are not primed: their corners twice cost more than the pixels
/// it saves.
#[test]
fn an_unmirrored_group_is_drawn_once() {
    let Some(gpu) = gpu_metered() else { return };
    let runs = |layer| {
        let mut field = Field::of(mesh::block(0.05), 0, false);
        let things = (0..COUNT).map(thing).collect();
        field.props.add(0, layer, mesh::block(0.05), things);
        let mut stage = staged(&gpu, &field);
        stage.meter(&gpu);
        shot(&gpu, &mut stage, &mut field, &[look(0.0)]);
        stage.spent(&gpu).runs.map(|[vertex, _]| vertex)
    };
    let (Some(twice), Some(once)) = (runs(Layer::Bare), runs(Layer::Unmirrored)) else {
        return;
    };
    assert!(once * 4 < twice * 3, "{once} corner runs, primed {twice}");
}

/// Glass is drawn whole after the rest: sifting it would be work for nothing.
#[test]
fn a_sifted_sheet_costs_no_sifting() {
    let Some(gpu) = gpu_metered() else { return };
    let mut field = Field::new(false);
    let group = field
        .props
        .add(0, Layer::Sheet, mesh::block(0.05), vec![thing(0)]);
    field.props.sift(group);

    let mut stage = staged(&gpu, &field);
    stage.meter(&gpu);
    shot(&gpu, &mut stage, &mut field, &[look(0.0)]);
    let passes = stage.spent(&gpu).passes;
    assert!(passes.iter().all(|(name, _)| *name != "sift"), "{passes:?}");
}

/// A block `size` wide, made at `at`: seen 6.5 m higher.
fn block(size: Vec3, at: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, vec3(0.9, 0.5, 0.2))
}

/// A thing whose middle is far outside the view may reach into it.
#[test]
fn a_large_thing_at_the_edge_is_seen() {
    let Some(gpu) = gpu() else { return };
    let row = |sifted| {
        let things = (-5..=5)
            .map(|i| block(Vec3::splat(6.0), vec3(i as f32 * 7.0, -9.0, -14.0)))
            .collect();
        Field::with(things, sifted)
    };
    for turn in [0.0, 0.1, 0.2, 0.3, 0.45] {
        let all = shoot(&gpu, row(false), &[look(turn)]);
        let kept = shoot(&gpu, row(true), &[look(turn)]);
        let off = off(&all[0], &kept[0]);
        assert!(off == 0, "turned {turn}: {off} values differ");
    }
}

/// The shadow maps look from the sun: they need what the eye does not see.
#[test]
fn what_is_out_of_view_still_throws_its_shadow() {
    let Some(gpu) = gpu() else { return };
    let yard = |casters: bool, sifted| {
        let mut things = vec![block(vec3(40.0, 0.2, 40.0), vec3(0.0, -10.6, -10.0))];
        if casters {
            let above = |x| block(Vec3::splat(2.0), vec3(x, 2.5, -14.0));
            things.extend([-4.0, 0.0, 4.0].map(above));
        }
        Field::with(things, sifted)
    };
    let bare = shoot(&gpu, yard(false, false), &[look(0.0)]);
    let all = shoot(&gpu, yard(true, false), &[look(0.0)]);
    // The second frame: before the first there is nothing kept to cast from by mistake.
    let mut field = yard(true, true);
    let mut stage = staged(&gpu, &field);
    shot(&gpu, &mut stage, &mut field, &[look(0.0)]);
    let kept = shot(&gpu, &mut stage, &mut field, &[look(0.0)]);
    assert!(off(&bare[0], &all[0]) > 100, "no shadow to be seen");
    let off = off(&all[0], &kept[0]);
    assert!(off == 0, "{off} values differ");
}

/// Another mesh has another ball and other numbers to draw by.
#[test]
fn a_sifted_group_follows_its_mesh() {
    let Some(gpu) = gpu() else { return };
    let view = [look(0.0)];
    let mut field = Field::of(mesh::block(0.05), COUNT, true);
    let mut stage = staged(&gpu, &field);
    shot(&gpu, &mut stage, &mut field, &view);

    // Much larger: blocks beside the view reach into it, which the old ball round them
    // would not.
    let grown = || {
        let mut grown = Mesh::default();
        let by = Affine3A::from_scale(Vec3::splat(GROWN));
        grown.join(&mesh::block(0.05), by, Vec3::ONE);
        grown
    };
    field.props.reshape(0, grown());
    let kept = shot(&gpu, &mut stage, &mut field, &view);
    let all = shoot(&gpu, Field::of(grown(), COUNT, false), &view);
    let off = off(&all[0], &kept[0]);
    assert!(off == 0, "{off} values differ");
}

/// The mirrored picture looks from under the water: it shows what the eye itself cannot see,
/// also of a sifted group.
#[test]
fn a_thing_out_of_view_is_still_mirrored() {
    let Some(gpu) = gpu() else { return };
    let water = |lit: bool, sifted: bool| {
        let block = pond::thing(Vec3::splat(0.5), vec3(0.0, 7.0, -12.0), Vec3::ONE).glow(12.0);
        let things = if lit { vec![block] } else { Vec::new() };
        let mut scene = pond::Pond::new(things, pond::STILL);
        if sifted {
            scene.props.sift(0);
        }
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let now = Now {
            props: &scene.props,
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        // A metre above the water, looking down on it: the block is well above the picture,
        // further than the sifting's leeway.
        let view = View {
            at: vec3(0.0, 1.0, 0.0),
            ..look(0.0)
        };
        still(&gpu, &mut stage, &[view], SIZE, &now).expect("a picture")
    };
    let (none, all, kept) = (water(false, false), water(true, false), water(true, true));
    assert!(off(&none[0], &all[0]) > 20, "no image in the water");
    let off = off(&all[0], &kept[0]);
    assert!(off == 0, "{off} values differ");
}
