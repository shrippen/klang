//! Shadow maps: what the sun and the nearest spots see. Drawn once, however many eyes look.

use glam::{Mat4, Vec3};

use super::airlight::{Airlight, Cut};
use super::painter::Painter;
use super::store::{self, SPOTS, Store};
use crate::light::{Lamp, Sun};
use crate::meter::{Rec, Tally};

const LAYERS: u32 = 1 + SPOTS as u32;
/// The far map's layer, behind the others; only scenes that want it have one.
const FAR: u32 = LAYERS;
/// Metres by which the far map's window jumps on. A whole part of the step of `Land::shift`,
/// so that it stays put in the world when the pictures' zero moves.
const FAR_STEP: f32 = 16.0;

/// Radii towards the sun within which things still throw shadows into its map. With a low sun
/// trees on a crest do from far off: where a far map follows (`outward` in `kernel.wgsl`),
/// both have to know the same ones, or their shadows jump where one goes over into the other.
pub const TOWARDS: f32 = 4.0;
pub const TOWARDS_FAR: f32 = 10.0;

/// The sun's view of `radius` metres about `sun.about`, for the far shadows.
pub fn farmap(sun: &Sun, radius: f32, side: u32) -> Mat4 {
    let about = (sun.about / FAR_STEP).round() * FAR_STEP;
    let wide = Sun {
        about,
        radius,
        ..*sun
    };
    sunmap(&wide, side, TOWARDS)
}

/// What the sun's maps are drawn with this frame.
pub struct Shades {
    pub near: Mat4,
    /// The far map and its radius.
    pub far: Option<(Mat4, f32)>,
}

/// Whether a scene's shadows reach beyond the sun's fine map (`Scene::far_shade`).
#[derive(Clone, Copy)]
pub enum Far {
    Without,
    With,
}

pub struct Shade {
    /// Group 1 of the passes that light by the maps.
    pub group: wgpu::BindGroup,
    /// The same without the air's volume: while it is filled.
    pub airless: wgpu::BindGroup,
    pub air: Airlight,
    /// Stands in for the volume there.
    clear: Airlight,
    layers: Vec<wgpu::TextureView>,
    froms: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    side: u32,
}

/// Layout of `Shade::group`.
pub fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shade"),
        entries: &[
            store::texture(
                0,
                wgpu::TextureSampleType::Depth,
                wgpu::TextureViewDimension::D2Array,
            ),
            store::sampler(1, wgpu::SamplerBindingType::Comparison),
            store::texture(2, store::SMOOTH, wgpu::TextureViewDimension::D3),
            store::texture(3, store::SMOOTH, wgpu::TextureViewDimension::D2Array),
            store::uniform(4),
        ],
    })
}

/// Layout of what a map is drawn with.
pub fn from_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shade from"),
        entries: &[store::uniform(0)],
    })
}

/// The sun's view of the things near `about`. It moves in whole pixels of its map: edges of
/// shadows do not crawl while the scene glides.
pub fn sunmap(sun: &Sun, side: u32, towards: f32) -> Mat4 {
    let way = sun.way.normalize_or(Vec3::Y);
    let up = if way.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let turn = Mat4::look_to_rh(Vec3::ZERO, -way, up);
    let r = sun.radius.max(0.1);
    let pixel = 2.0 * r / side as f32;
    let middle = turn.transform_point3(sun.about);
    let x = (middle.x / pixel).round() * pixel;
    let y = (middle.y / pixel).round() * pixel;
    // Things outside, between the sun and the circle, throw shadows into it as well.
    let z = -middle.z;
    Mat4::orthographic_rh(x - r, x + r, y - r, y + r, z - towards * r, z + 2.0 * r) * turn
}

pub fn spotmap(lamp: &Lamp) -> Mat4 {
    let up = if lamp.way.y.abs() > 0.95 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let angle = (lamp.spread.clamp(-0.9, 0.999).acos() * 2.1).min(2.9);
    Mat4::perspective_rh(angle, 1.0, 0.1, lamp.reach.max(1.0))
        * Mat4::look_to_rh(lamp.at, lamp.way, up)
}

impl Shade {
    pub fn new(device: &wgpu::Device, side: u32, far: Far, air: Option<Cut>) -> Self {
        let count = match far {
            Far::Without => LAYERS,
            Far::With => LAYERS + 1,
        };
        let maps = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shade"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let layers = (0..count)
            .map(|layer| {
                maps.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let nearer = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let all = maps.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let (air, clear) = (Airlight::new(device, air), Airlight::new(device, None));
        let layout = layout(device);
        let with = |volume: &wgpu::TextureView| {
            let parts = [
                wgpu::BindingResource::TextureView(&all),
                wgpu::BindingResource::Sampler(&nearer),
                wgpu::BindingResource::TextureView(volume),
                wgpu::BindingResource::TextureView(&air.gates),
                air.numbers.as_entire_binding(),
            ];
            store::group(device, &layout, parts)
        };
        let (group, airless) = (with(&air.volume), with(&clear.volume));
        let from = from_layout(device);
        let froms = (0..count)
            .map(|_| {
                let buffer = store::buffer(device, size_of::<Mat4>());
                let group = store::group(device, &from, [buffer.as_entire_binding()]);
                (buffer, group)
            })
            .collect();
        Self {
            group,
            airless,
            air,
            clear,
            layers,
            froms,
            side,
        }
    }

    /// What the coarsest square of gates goes on from: nothing.
    pub fn spare(&self) -> &wgpu::TextureView {
        self.clear.layer()
    }

    /// Whether maps and air are of this size.
    pub fn fits(&self, side: u32, air: Option<Cut>) -> bool {
        self.side == side && self.air.fits(air)
    }

    pub fn side(&self) -> u32 {
        self.side
    }

    /// Draws a map for each matrix: the sun's first (None: it does not shine), then the spots'.
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        store: &Store,
        painter: &Painter,
        hidden: u32,
        maps: impl Iterator<Item = Option<Mat4>>,
    ) {
        for (layer, matrix) in (0..LAYERS).zip(maps) {
            let Some(matrix) = matrix else { continue };
            self.one(queue, rec, store, (layer, matrix), |pass, tally| {
                painter.cast(pass, tally, hidden);
            });
        }
    }

    /// Draws the far map, with what of the land throws that far.
    pub fn draw_far(
        &self,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        store: &Store,
        painter: &Painter,
        matrix: Mat4,
    ) {
        self.one(queue, rec, store, (FAR, matrix), |pass, tally| {
            painter.cast_far(pass, tally);
        });
    }

    fn one(
        &self,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        store: &Store,
        (layer, matrix): (u32, Mat4),
        cast: impl FnOnce(&mut wgpu::RenderPass, &mut Tally),
    ) {
        let (buffer, from) = &self.froms[layer as usize];
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&matrix));
        let what = wgpu::RenderPassDescriptor {
            depth_stencil_attachment: Some(super::painter::fresh_depth(
                &self.layers[layer as usize],
            )),
            ..Default::default()
        };
        rec.pass("shade", what, |pass, tally| {
            pass.set_bind_group(0, &store.groups[0], &[]);
            pass.set_bind_group(1, from, &[]);
            cast(pass, tally);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_suns_map_holds_what_is_near_and_moves_in_whole_pixels() {
        let sun = |x: f32| Sun {
            way: Vec3::new(0.3, 1.0, 0.2),
            colour: Vec3::ONE,
            beams: 0.0,
            about: Vec3::new(x, 0.0, -5.0),
            radius: 20.0,
        };
        let map = sunmap(&sun(100.0), 1024, TOWARDS);
        let p = map.project_point3(Vec3::new(105.0, 2.0, -12.0));
        assert!(
            p.x.abs() < 1.0 && p.y.abs() < 1.0 && (0.0..1.0).contains(&p.z),
            "{p}"
        );

        let still = Vec3::new(101.0, 0.0, -4.0);
        let moved =
            sunmap(&sun(100.3), 1024, TOWARDS).project_point3(still) - map.project_point3(still);
        let pixels = moved.x * 512.0;
        assert!((pixels - pixels.round()).abs() < 0.02, "{pixels}");
    }
}
