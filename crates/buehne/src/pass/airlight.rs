//! The air of a scene, lit by sun and lamps (`shaders/airlight.wgsl`): a volume over the
//! picture that says for every ray and distance what the air lends and leaves. Filled once a
//! frame for all eyes; a surface asks it once (`airlight` in `airlight_kit.wgsl`), however
//! much hangs in the air.

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Vec2, Vec3, Vec4, vec4};

use super::knead::Noise;
use super::store;
use super::{LIGHT, whole};
use crate::air::{Air, MISTS, Mist, Over};
use crate::meter::Rec;
use crate::quality::Quality;
use crate::view::{Lens, View};

/// Squares of gates, each `COARSER` times as wide as the one before.
const GATES: u32 = 3;
const COARSER: f32 = 4.0;
/// Gates to a side of a square, and metres between two of the finest.
const SIDE: u32 = 256;
const CELL: f32 = 7.0;
/// Workgroups of both steps are this wide.
const GROUP: u32 = 8;
/// Air that reaches no farther, in metres, has nothing far to draw.
const NEAR_ONLY: f32 = 1000.0;
// The reads of the noise map, shared with the shader:
//
//   world = picture + origin        grows with the way
//   read  = world - drift * share   and with the wind
//                    │ mod the map's width, each read its own (here, in f64)
//                    ▼
//   shader: swirl(picture + shift, wisp)     small numbers, no seam
//
/// A map of noise is so many wisps wide.
const WIDE: f32 = 4.0;
/// Wisps of the reads of a layer, in its billows: the bend of its top, the finer stir, the rim.
const BEND_WIDE: f32 = 3.0;
const FINE_WIDE: f32 = 0.37;
const RIM_WIDE: f32 = 0.13;
/// Those reads with the share of the wind each goes with, in the shader's order. The wisps
/// themselves (1 billow) are the second.
const READS: [(f32, f64); 4] = [
    (BEND_WIDE, 1.0),
    (1.0, 1.0),
    (FINE_WIDE, 1.6),
    (RIM_WIDE, 2.2),
];
/// Metres of the dust's streaks in a lamp's cone, of the finer ones in those, and how much
/// they are drawn out upwards.
const STREAK: f32 = 1.6;
const STREAK_FINE: f32 = 0.3;
const STREAK_UP: f32 = 0.35;
/// No layer and no wisp is smaller than this, in metres.
const THINNEST: f32 = 0.01;

/// How finely the volume is cut: across, up and along the rays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut(pub [u32; 3]);

/// A scene without air.
const NOTHING: Cut = Cut([1; 3]);

impl Cut {
    /// A coarse one for a card that is none.
    const PLAINEST: Self = Self([48, 27, 32]);

    /// `far`: metres the air reaches (`Scene::air`).
    pub fn of(quality: &Quality, far: f32) -> Self {
        // Only the plainest tier goes without a lamp's shadow.
        if quality.spots == 0 {
            return Self::PLAINEST;
        }
        let steps = quality.air;
        // With a wide land: 256 x 144 x 128 at HIGH, fine enough for the ragged rim of a
        // wisp seen from far. Near: 192 x 108 x 96.
        if far > NEAR_ONLY {
            return Self([
                96 + 20 * steps / 3,
                54 + 15 * steps / 4,
                48 + 10 * steps / 3,
            ]);
        }
        Self([96 + 4 * steps, 54 + 9 * steps / 4, 48 + 2 * steps])
    }
}

/// `Mist` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Layer {
    low: f32,
    high: f32,
    density: f32,
    ragged: f32,
    colour: Vec3,
    billow: f32,
    reach: f32,
    pad: [f32; 3],
}

/// A number that is none would spoil the whole volume: it counts as 0.
fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

impl From<&Mist> for Layer {
    fn from(m: &Mist) -> Self {
        let low = finite(m.low);
        Self {
            low,
            high: finite(m.high).max(low + THINNEST),
            density: finite(m.density).max(0.0),
            ragged: finite(m.ragged).clamp(0.0, 1.0),
            colour: Vec3::from(m.colour.to_array().map(finite)),
            billow: finite(m.billow).max(THINNEST),
            reach: finite(m.reach).max(0.0),
            pad: [0.0; 3],
        }
    }
}

/// What every shader that asks the air begins with: what it shares with Rust, and
/// `airlight_kit.wgsl`.
pub fn kit() -> String {
    let measures = format!(
        "const MISTS = {MISTS}u;\nconst WIDE = {WIDE:?};\nconst BEND_WIDE = {BEND_WIDE:?};\nconst FINE_WIDE = {FINE_WIDE:?};\n\
         const RIM_WIDE = {RIM_WIDE:?};\nconst STREAK = {STREAK:?};\nconst STREAK_FINE = {STREAK_FINE:?};\n\
         const STREAK_UP = {STREAK_UP:?};\n"
    );
    measures + include_str!("../../shaders/airlight_kit.wgsl")
}

/// What to add to a place of the picture for a read of wisps of `wisp` metres at `world`:
/// only what is left of whole maps, which look alike.
fn shift(world: DVec3, wisp: f32) -> Vec4 {
    let map = f64::from(wisp * WIDE);
    let world = if world.is_finite() {
        world
    } else {
        DVec3::ZERO
    };
    world.rem_euclid(DVec3::splat(map)).as_vec3().extend(0.0)
}

fn shifts(air: &Air, billow: f32) -> [Vec4; READS.len()] {
    READS.map(|(wide, wind)| shift(air.origin - air.drift * wind, billow * wide))
}

fn dust(air: &Air) -> [Vec4; 2] {
    let squash = DVec3::new(1.0, f64::from(STREAK_UP), 1.0);
    let world = (air.origin - air.drift * 0.5) * squash;
    [
        shift(world, STREAK),
        shift(world - air.drift, STREAK * STREAK_FINE),
    ]
}

/// `Aether` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    see: Mat4,
    back: Mat4,
    at: Vec3,
    far: f32,
    gates: [Vec4; GATES as usize],
    count: u32,
    grounded: u32,
    bare: u32,
    pad: u32,
    indoors: Vec4,
    dust: [Vec4; 2],
    shifts: [[Vec4; READS.len()]; MISTS],
    mists: [Layer; MISTS],
}

/// The textures surfaces read, part of the shadow maps' group.
pub struct Airlight {
    cut: Cut,
    pub volume: wgpu::TextureView,
    pub gates: wgpu::TextureView,
    pub numbers: wgpu::Buffer,
    layers: Vec<wgpu::TextureView>,
}

fn stored(
    device: &wgpu::Device,
    [width, height, deep]: [u32; 3],
    dimension: wgpu::TextureDimension,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("airlight"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: deep,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format: LIGHT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Airlight {
    /// None: clear air, at next to no cost.
    pub fn new(device: &wgpu::Device, cut: Option<Cut>) -> Self {
        let side = if cut.is_some() { SIDE } else { 1 };
        let cut = cut.unwrap_or(NOTHING);
        let gates = stored(device, [side, side, GATES], wgpu::TextureDimension::D2);
        let layers = (0..GATES)
            .map(|layer| {
                gates.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Self {
            volume: whole(&stored(device, cut.0, wgpu::TextureDimension::D3)),
            gates: gates.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            numbers: store::buffer(device, size_of::<Numbers>()),
            layers,
            cut,
        }
    }

    /// Whether this is cut as `cut` says.
    pub fn fits(&self, cut: Option<Cut>) -> bool {
        self.cut == cut.unwrap_or(NOTHING)
    }

    /// The finest square of gates.
    pub fn layer(&self) -> &wgpu::TextureView {
        &self.layers[0]
    }

    /// Where the volume lies this frame: over what `view` sees, `far` metres deep, with
    /// what `air` holds.
    pub fn tell(&self, queue: &wgpu::Queue, view: &View, far: f32, air: &Air, ground: Ground) {
        if self.cut == NOTHING {
            return;
        }
        let see = view.matrix();
        let mists = layers(&air.mists);
        let numbers = Numbers {
            see,
            back: see.inverse(),
            at: view.at,
            far,
            gates: gates(Vec2::new(view.at.x, view.at.z)),
            count: air.mists.len().min(MISTS) as u32,
            grounded: grounded(&air.mists),
            bare: u32::from(ground == Ground::None),
            pad: 0,
            indoors: Vec4::from(air.indoors.to_array().map(finite)),
            dust: dust(air),
            shifts: mists.map(|m| shifts(air, m.billow)),
            mists,
        };
        queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
    }
}

/// Whether the scene has land under its air.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Land,
    None,
}

fn grounded(mists: &[Mist]) -> u32 {
    let over = mists.iter().take(MISTS).enumerate();
    let grounded = over.filter(|(_, m)| m.over == Over::Ground);
    grounded.fold(0, |bits, (i, _)| bits | 1 << i)
}

fn layers(mists: &[Mist]) -> [Layer; MISTS] {
    let mut layers = [Layer::default(); MISTS];
    for (to, mist) in layers.iter_mut().zip(mists) {
        *to = mist.into();
    }
    layers
}

/// One view that sees all that `views` see, with `slack` radians to each side; the eyes of a
/// head look the same way. None without any.
pub fn joined(views: impl Iterator<Item = View>, slack: f32) -> Option<View> {
    let wide = |all: View, view: View| View {
        lens: Lens {
            left: all.lens.left.min(view.lens.left),
            right: all.lens.right.max(view.lens.right),
            up: all.lens.up.max(view.lens.up),
            down: all.lens.down.min(view.lens.down),
        },
        ..all
    };
    let all = views.reduce(wide)?;
    Some(View {
        lens: all.lens.wider(slack),
        ..all
    })
}

/// The squares around `head`. They move on by whole cells: edges of shadows do not crawl.
fn gates(head: Vec2) -> [Vec4; GATES as usize] {
    let mut cell = CELL;
    [(); GATES as usize].map(|()| {
        let middle = (head / cell).round() * cell;
        let square = vec4(middle.x, middle.y, cell, 0.0);
        cell *= COARSER;
        square
    })
}

/// What fills the air of one scene.
pub struct Filler {
    /// None without land: the sun has no gates.
    raise: Option<wgpu::ComputePipeline>,
    fill: wgpu::ComputePipeline,
    raised: wgpu::BindGroupLayout,
    filled: wgpu::BindGroupLayout,
    levels: Vec<wgpu::Buffer>,
    noise: Noise,
}

fn storing(binding: u32, view_dimension: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: LIGHT,
            view_dimension,
        },
        count: None,
    }
}

impl Filler {
    /// `shader` is the scene's whole module; `groups`: the layouts of frame and maps,
    /// `land` that of the land, if the scene has one.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        groups: [&wgpu::BindGroupLayout; 2],
        land: Option<&wgpu::BindGroupLayout>,
    ) -> Self {
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("airlight"),
                entries,
            })
        };
        let (flat, solid) = (
            wgpu::TextureViewDimension::D2,
            wgpu::TextureViewDimension::D3,
        );
        let raised = layout(&[
            storing(0, flat),
            store::texture(1, store::SMOOTH, flat),
            store::uniform(2),
            store::uniform(4),
        ]);
        let filled = layout(&[
            storing(3, solid),
            store::uniform(4),
            store::texture(5, store::SMOOTH, solid),
            store::sampler(6, wgpu::SamplerBindingType::Filtering),
        ]);
        let [frame, maps] = groups.map(Some);
        let pipeline = |entry, maps, own| {
            let lined = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("airlight"),
                bind_group_layouts: &[frame, maps, land, Some(own)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&lined),
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let levels = (0..GATES).map(|level| {
            let bytes = [level, 0, 0, 0];
            super::filled(
                device,
                "airlight",
                bytemuck::bytes_of(&bytes),
                wgpu::BufferUsages::UNIFORM,
            )
        });
        Self {
            raise: land.map(|_| pipeline("raise", None, &raised)),
            fill: pipeline("fill", maps, &filled),
            levels: levels.collect(),
            raised,
            filled,
            noise: Noise::new(device, shader),
        }
    }

    fn bound(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        parts: &[(u32, wgpu::BindingResource)],
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = parts
            .iter()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: resource.clone(),
            })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("airlight"),
            layout,
            entries: &entries,
        })
    }

    /// The squares of gates, the coarsest first.
    fn raise(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        [frame, land]: [&wgpu::BindGroup; 2],
        (air, spare): (&Airlight, &wgpu::TextureView),
    ) {
        let Some(raise) = &self.raise else { return };
        let view = wgpu::BindingResource::TextureView;
        let of_level = |level: usize| {
            // The coarsest goes on from none.
            let coarser = air.layers.get(level + 1).unwrap_or(spare);
            let parts = [
                (0, view(&air.layers[level])),
                (1, view(coarser)),
                (2, self.levels[level].as_entire_binding()),
                (4, air.numbers.as_entire_binding()),
            ];
            self.bound(device, &self.raised, &parts)
        };
        let squares: Vec<_> = (0..GATES as usize).rev().map(of_level).collect();
        rec.compute("air gates", |pass, _| {
            pass.set_pipeline(raise);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(2, land, &[0]);
            for square in &squares {
                pass.set_bind_group(3, square, &[]);
                pass.dispatch_workgroups(SIDE / GROUP, SIDE / GROUP, 1);
            }
        });
    }

    /// Fills `air`. `groups`: the frame, the maps without the volume (it is written here) and
    /// the land, if there is one.
    pub fn run(
        &mut self,
        device: &wgpu::Device,
        rec: &mut Rec,
        [frame, maps, land]: [Option<&wgpu::BindGroup>; 3],
        (air, spare): (&Airlight, &wgpu::TextureView),
    ) {
        let (Some(frame), Some(maps)) = (frame, maps) else {
            return;
        };
        if let Some(land) = land {
            self.raise(device, rec, [frame, land], (air, spare));
        }
        let view = wgpu::BindingResource::TextureView;
        let parts = [
            (3, view(&air.volume)),
            (4, air.numbers.as_entire_binding()),
            (5, view(&self.noise.view)),
            (6, wgpu::BindingResource::Sampler(&self.noise.wrap)),
        ];
        let volume = self.bound(device, &self.filled, &parts);
        let noise = &mut self.noise;
        rec.compute("air light", |pass, _| {
            // Its group 2 is its own: the land's is bound after it.
            noise.make(pass);
            pass.set_pipeline(&self.fill);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, maps, &[]);
            if let Some(land) = land {
                pass.set_bind_group(2, land, &[0]);
            }
            pass.set_bind_group(3, &volume, &[]);
            let [x, y, _] = air.cut.0.map(|n| n.div_ceil(GROUP));
            pass.dispatch_workgroups(x, y, 1);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_fit_the_shader() {
        assert_eq!(size_of::<Numbers>(), 704);
    }

    #[test]
    fn the_gates_stay_put_while_the_eye_moves_within_a_cell() {
        let [fine, .., coarse] = gates(Vec2::new(100.0, -40.0));
        let moved = gates(Vec2::new(101.0, -40.5));
        assert_eq!(fine, moved[0]);
        assert_eq!(coarse.z, CELL * COARSER * COARSER);
        assert_eq!(fine.x % CELL, 0.0);
    }
}
