//! The air of a scene with land, lit by the sun (`shaders/airlight.wgsl`): a volume over the
//! picture that says for every ray and distance what the air lends and leaves. Filled once a
//! frame for all eyes; a surface asks it once (`airlight` in `airlight_kit.wgsl`), however
//! much hangs in the air.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4, vec4};

use super::store;
use super::{LIGHT, whole};
use crate::meter::Rec;
use crate::view::{Lens, View};

/// Squares of gates, each `COARSER` times as wide as the one before.
const GATES: u32 = 3;
const COARSER: f32 = 4.0;
/// Gates to a side of a square, and metres between two of the finest.
const SIDE: u32 = 256;
const CELL: f32 = 7.0;
/// Workgroups of both steps are this wide.
const GROUP: u32 = 8;

/// How finely the volume is cut: across, up and along the rays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut(pub [u32; 3]);

/// A scene without air.
const NOTHING: Cut = Cut([1; 3]);

impl Cut {
    /// For a quality with so many steps through the air.
    pub fn of(steps: u32) -> Self {
        Self([96 + 4 * steps, 54 + 9 * steps / 4, 48 + 2 * steps])
    }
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

    /// Where the volume lies this frame: over what `view` sees, `far` metres deep.
    pub fn tell(&self, queue: &wgpu::Queue, view: &View, far: f32) {
        if self.cut == NOTHING {
            return;
        }
        let see = view.matrix();
        let numbers = Numbers {
            see,
            back: see.inverse(),
            at: view.at,
            far,
            gates: gates(Vec2::new(view.at.x, view.at.z)),
        };
        queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
    }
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
    raise: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
    raised: wgpu::BindGroupLayout,
    filled: wgpu::BindGroupLayout,
    levels: Vec<wgpu::Buffer>,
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
    /// `shader` is the scene's whole module; `groups`: the layouts of frame, maps and land.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        groups: [&wgpu::BindGroupLayout; 3],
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
        let filled = layout(&[storing(3, solid), store::uniform(4)]);
        let [frame, maps, land] = groups.map(Some);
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
            raise: pipeline("raise", None, &raised),
            fill: pipeline("fill", maps, &filled),
            levels: levels.collect(),
            raised,
            filled,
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

    /// Fills `air`. `groups`: the frame, the maps without the volume (it is written here) and
    /// the land.
    pub fn run(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        groups: [&wgpu::BindGroup; 3],
        (air, spare): (&Airlight, &wgpu::TextureView),
    ) {
        let view = wgpu::BindingResource::TextureView;
        let [frame, maps, land] = groups;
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
        let parts = [(3, view(&air.volume)), (4, air.numbers.as_entire_binding())];
        let volume = self.bound(device, &self.filled, &parts);
        rec.compute("air gates", |pass, _| {
            pass.set_pipeline(&self.raise);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(2, land, &[0]);
            for square in &squares {
                pass.set_bind_group(3, square, &[]);
                pass.dispatch_workgroups(SIDE / GROUP, SIDE / GROUP, 1);
            }
        });
        rec.compute("air light", |pass, _| {
            pass.set_pipeline(&self.fill);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, maps, &[]);
            pass.set_bind_group(2, land, &[0]);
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
        assert_eq!(size_of::<Numbers>(), 192);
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
