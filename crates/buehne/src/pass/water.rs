//! A scene's water on the card (`shaders/water.wgsl`): the pictures each eye's surface is
//! made of, and the pass that draws it. `painter.rs` draws the things into them.
//!
//! ```text
//!  mirrored eye ──► mirror (small, one layer per level) ─┐
//!  eye ──► solid scene ──► below (its light, distance) ──┼─► surface, into picture and depth
//!                                                        ┘
//! ```
//! A scene without water has none of this.

use std::cell::Cell;
use std::fmt::Write;

use glam::{Mat4, Vec3, Vec4};

use super::store::{self, EYES, Look, Moment, SMOOTH, Store};
use super::{DEPTH, LIGHT, shade, whole};
use crate::quality::Quality;
use crate::scene::{WATERS, Water};
use crate::view::View;

/// Levels closer than this are one level: one mirrored picture does for both.
const SAME_LEVEL: f32 = 1e-3;
/// The mirrored picture cuts off this far behind the surface, so no gap opens at it.
const OVERLAP: f32 = 0.02;
/// The mirrored eye stays at least this far behind the cut: an eye in the surface has one.
const BEHIND: f32 = 0.01;
/// Bindings of group 2 as `water.wgsl` declares them.
const BELOW: u32 = 9;
const MIRROR: u32 = 10;

/// The levels of `waters`, each once, and the number of each water's level.
fn levels(waters: &[Water]) -> (Vec<f32>, Vec<usize>) {
    let mut all: Vec<f32> = Vec::new();
    let of = waters.iter().map(|water| {
        let same = all.iter().position(|l| (l - water.at.y).abs() < SAME_LEVEL);
        same.unwrap_or_else(|| {
            all.push(water.at.y);
            all.len() - 1
        })
    });
    let of = of.collect();
    (all, of)
}

fn number(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// The WGSL that tells the shader where the sheets lie.
pub fn constants(waters: &[Water]) -> String {
    let waters = &waters[..waters.len().min(WATERS)];
    let (_, layers) = levels(waters);
    let (mut at, mut half) = (String::new(), String::new());
    let told = waters.iter().zip(layers).map(|(w, layer)| (Some(w), layer));
    for (water, layer) in told.chain(std::iter::repeat((None, 0))).take(WATERS) {
        let middle = water.map_or(Vec3::ZERO, |w| w.at).to_array().map(number);
        let wide = water.map_or([0.0; 2], |w| w.half.abs().to_array().map(number));
        let _ = write!(
            at,
            "vec4f({:?}, {:?}, {:?}, 0.),",
            middle[0], middle[1], middle[2]
        );
        let _ = write!(half, "vec4f({:?}, {:?}, {layer}., 0.),", wide[0], wide[1]);
    }
    format!(
        "const WATER_N: u32 = {}u;
        var<private> water_at: array<vec4f, 4> = array<vec4f, 4>({at});
        var<private> water_half: array<vec4f, 4> = array<vec4f, 4>({half});",
        waters.len()
    )
}

/// How the scene is seen in a level mirror at height `level`: the matrices `see` and `back`
/// of the mirrored eye, and where it is. Only what lies on the eye's side of the level is
/// drawn (the near plane is laid into it), and the picture is turned left to right, so faces
/// keep their winding.
fn mirrored(view: &View, level: f32) -> (Mat4, Mat4, Vec3) {
    let side = if view.at.y >= level { 1.0 } else { -1.0 };
    let high = (view.at.y - level) * side;
    let flip =
        Mat4::from_translation(Vec3::Y * 2.0 * level) * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
    let eye = Mat4::from_rotation_translation(view.turned, view.at).inverse();
    let lens = view.matrix() * eye.inverse();
    let seen = eye * flip;

    // The plane in the mirrored eye's space: what it keeps has `dot >= 0`.
    let bias = OVERLAP.min(high - BEHIND);
    let world = Vec4::new(0.0, side, 0.0, bias - side * level);
    let plane = seen.inverse().transpose() * world;
    let corner = lens.inverse() * Vec4::new(plane.x.signum(), plane.y.signum(), 1.0, 1.0);
    let near = plane * (lens.row(3).dot(corner) / plane.dot(corner));
    let cut = Mat4::from_cols(lens.row(0), lens.row(1), near, lens.row(3)).transpose();

    let turn = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    let see = turn * cut * seen;
    let back = (turn * lens * seen).inverse();
    (see, back, flip.transform_point3(view.at))
}

/// What one eye's surface is drawn from.
struct Sheets {
    size: [u32; 2],
    mirror_size: [u32; 2],
    below: wgpu::TextureView,
    /// One view a level to draw into; none without mirrored pictures.
    layers: Vec<wgpu::TextureView>,
    depth: wgpu::TextureView,
    group: wgpu::BindGroup,
}

pub struct Waters {
    waters: Vec<Water>,
    levels: Vec<f32>,
    /// The level of each water.
    of: Vec<usize>,
    /// `Setting::dry` of the frame at hand.
    dry: Cell<u32>,
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    lined: wgpu::PipelineLayout,
    /// From above the surface, and from under it.
    pipelines: [wgpu::RenderPipeline; 2],
    samples: u32,
    /// The numbers of each mirrored eye: `EYES` for each level.
    frames: Vec<wgpu::Buffer>,
    eyes: Vec<Sheets>,
    /// Which eyes are under water.
    under: [Cell<bool>; EYES],
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    compare: wgpu::CompareFunction,
    samples: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("water"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("wash"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("water"),
            compilation_options: Default::default(),
            targets: &[Some(LIGHT.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// From above, things in front stay; from below, the water dims all there is.
fn pipelines(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
) -> [wgpu::RenderPipeline; 2] {
    [
        wgpu::CompareFunction::LessEqual,
        wgpu::CompareFunction::Always,
    ]
    .map(|compare| pipeline(device, shader, layout, compare, samples))
}

fn texture(
    device: &wgpu::Device,
    size: [u32; 2],
    layers: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Waters {
    /// `shader` is the scene's whole module, `frame` the layout of group 0.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        waters: &[Water],
        samples: u32,
    ) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let waters = waters[..waters.len().min(WATERS)].to_vec();
        let (levels, of) = levels(&waters);
        let two = wgpu::TextureViewDimension::D2;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
            entries: &[
                store::texture(BELOW, SMOOTH, two),
                store::texture(MIRROR, SMOOTH, wgpu::TextureViewDimension::D2Array),
            ],
        });
        let lined = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(frame), Some(&shade::layout(device)), Some(&layout)],
            immediate_size: 0,
        });
        let frames = (0..EYES * levels.len())
            .map(|_| Store::numbers(device))
            .collect();
        let water = Self {
            pipelines: pipelines(device, shader, &lined, samples),
            shader: shader.clone(),
            waters,
            levels,
            of,
            dry: Cell::default(),
            layout,
            lined,
            samples,
            frames,
            eyes: Vec::new(),
            under: Default::default(),
        };
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(water),
        }
    }

    pub fn refine(&mut self, device: &wgpu::Device, samples: u32) {
        if self.samples != samples {
            self.samples = samples;
            self.pipelines = pipelines(device, &self.shader, &self.lined, samples);
        }
    }

    /// Makes what is as large as the eyes, where it is not yet.
    pub fn fit(&mut self, device: &wgpu::Device, sizes: &[[u32; 2]], quality: &Quality) {
        for (eye, &size) in sizes.iter().enumerate() {
            let small = small(size, quality.mirror);
            let fits = |s: &Sheets| s.size == size && s.mirror_size == small;
            if self.eyes.get(eye).is_some_and(fits) {
                continue;
            }
            self.eyes.truncate(eye);
            self.eyes.push(self.sheets(device, size, small));
        }
    }

    /// Gives back the eyes' textures; `fit` makes them anew.
    pub fn release(&mut self) {
        self.eyes.clear();
    }

    fn sheets(&self, device: &wgpu::Device, size: [u32; 2], mirror_size: [u32; 2]) -> Sheets {
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        // One sample a pixel is copied into it, several are resolved.
        let usage = read | wgpu::TextureUsages::COPY_DST;
        let below = whole(&texture(device, size, 1, LIGHT, usage));
        let mirrors = mirror_size != [1, 1];
        let layers = if mirrors { self.levels.len() as u32 } else { 1 };
        let mirror = texture(device, mirror_size, layers, LIGHT, read);
        let depth = texture(device, mirror_size, 1, DEPTH, wgpu::TextureUsages::empty());
        let all = mirror.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water"),
            layout: &self.layout,
            entries: &[entry(BELOW, &below), entry(MIRROR, &all)],
        });
        let layers = (0..if mirrors { layers } else { 0 })
            .map(|layer| {
                mirror.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Sheets {
            size,
            mirror_size,
            below,
            layers,
            depth: whole(&depth),
            group,
        }
    }

    /// Writes the numbers of eye `eye`'s mirrored pictures, `size` its drawn picture.
    pub fn tell(&self, queue: &wgpu::Queue, eye: usize, view: &View, size: [u32; 2], now: &Moment) {
        self.dry.set(now.setting.dry);
        let under = self.waters.iter().enumerate().any(|(i, w)| {
            if !self.there(i) {
                return false;
            }
            let off = (view.at - w.at).abs();
            view.at.y < w.at.y && off.x <= w.half.x && off.z <= w.half.y
        });
        self.under[eye].set(under);
        let small = small(size, now.quality.mirror).map(|n| n as f32);
        for (level, &height) in self.levels.iter().enumerate() {
            let buffer = &self.frames[level * EYES + eye];
            let (see, back, at) = mirrored(view, height);
            let seen = (Look::Mirrored, [see, back], at);
            Store::write(queue, buffer, seen, small.into(), now);
        }
    }

    fn there(&self, water: usize) -> bool {
        self.dry.get() >> water & 1 == 0
    }

    /// Whether any water is there in this frame.
    pub fn any_there(&self) -> bool {
        (0..self.waters.len()).any(|i| self.there(i))
    }

    /// Eye `eye` sees from `view` after all: so do its mirrored pictures.
    pub fn turn(&self, queue: &wgpu::Queue, eye: usize, view: &View) {
        for (level, &height) in self.levels.iter().enumerate() {
            let (see, back, at) = mirrored(view, height);
            Store::moved(queue, &self.frames[level * EYES + eye], [see, back], at);
        }
    }

    /// The mirrored pictures eye `eye` needs: the numbers, the picture and its depth of each.
    pub fn mirrors(
        &self,
        eye: usize,
    ) -> impl Iterator<Item = (&wgpu::Buffer, &wgpu::TextureView, &wgpu::TextureView)> {
        let sheets = self.eyes.get(eye);
        sheets.into_iter().flat_map(move |sheets| {
            let layers = sheets.layers.iter().enumerate();
            let there = move |level: usize| {
                let mut waters = self.of.iter().enumerate();
                waters.any(|(i, of)| *of == level && self.there(i))
            };
            layers
                .filter(move |(level, _)| there(*level))
                .map(move |(level, view)| (&self.frames[level * EYES + eye], view, &sheets.depth))
        })
    }

    /// Where the solid scene of eye `eye` goes to be read by the surface.
    pub fn below(&self, eye: usize) -> Option<&wgpu::TextureView> {
        self.eyes.get(eye).map(|s| &s.below)
    }

    /// Draws the surface for eye `eye`; groups 0 and 1 are bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, eye: usize) {
        let Some(sheets) = self.eyes.get(eye) else {
            return;
        };
        pass.set_pipeline(&self.pipelines[usize::from(self.under[eye].get())]);
        pass.set_bind_group(2, &sheets.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The pixels of a mirrored picture for an eye of `size`; one by one: none.
fn small(size: [u32; 2], share: f32) -> [u32; 2] {
    if share <= 0.0 {
        return [1, 1];
    }
    size.map(|n| ((n as f32 * share) as u32).max(8))
}

#[cfg(test)]
mod tests {
    use glam::{Quat, vec2, vec3};

    use super::*;
    use crate::view::Lens;

    #[test]
    fn the_mirrored_eye_sees_what_the_surface_shows() {
        let view = View {
            at: vec3(1.0, 2.0, 0.0),
            turned: Quat::from_rotation_x(-0.3),
            lens: Lens::even(0.9, 1.5),
        };
        let (see, back, at) = mirrored(&view, 0.5);
        assert_eq!(at, vec3(1.0, -1.0, 0.0));
        // A point high up is seen where its image in the surface is, turned left to right.
        let high = vec3(0.3, 3.0, -6.0);
        let image = view.matrix().project_point3(vec3(0.3, -2.0, -6.0));
        let there = see.project_point3(high);
        assert!((there.x + image.x).abs() < 1e-4 && (there.y - image.y).abs() < 1e-4);
        // Under the surface nothing is drawn: nearer than the near plane.
        assert!(see.project_point3(vec3(0.3, 0.0, -6.0)).z < 0.0);
        assert!((0.0..1.0).contains(&there.z), "{there}");
        // The ray of that pixel leads there.
        let ray = back.project_point3(vec3(there.x, there.y, 1.0)) - at;
        let wanted = vec3(0.3, -2.0, -6.0) - view.at;
        let wanted = vec3(wanted.x, -wanted.y, wanted.z).normalize();
        assert!(ray.normalize().dot(wanted) > 0.9999, "{ray}");
    }

    #[test]
    fn an_eye_in_the_surface_has_a_mirror_too() {
        let view = View {
            at: Vec3::ZERO,
            turned: Quat::IDENTITY,
            lens: Lens::even(0.9, 1.0),
        };
        let (see, back, _) = mirrored(&view, 0.0);
        assert!(see.is_finite() && back.is_finite());
    }

    #[test]
    fn levels_are_told_once() {
        let sheet = |y: f32| Water {
            at: vec3(0.0, y, 0.0),
            half: vec2(1.0, 1.0),
        };
        let (all, of) = levels(&[sheet(0.0), sheet(1.0), sheet(0.0)]);
        assert_eq!((all, of), (vec![0.0, 1.0], vec![0, 1, 0]));
        let code = constants(&[sheet(f32::NAN); 9]);
        assert!(
            code.contains("WATER_N: u32 = 4u") && !code.contains("NaN"),
            "{code}"
        );
    }
}
