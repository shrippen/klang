//! The lit room: shadows, eight lamps, 4x MSAA in HDR and a last pass for the screen. The
//! load of a plain scene of the engine, not its design.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4, vec3};
use wgpu::util::DeviceExt;

use crate::painter::Moment;
use crate::target::{FORMAT, Target};

const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const SHADE_SIZE: u32 = 2048;
const CUBE_CORNERS: u32 = 36;

const STREET: f32 = 168.0;
const SPEED: f32 = 13.0;
const LANTERN_STEP: f32 = 14.0;
const HOUSES: usize = 2000;
const LAMPS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    at: [f32; 4],
    size: [f32; 4],
    colour: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Lamp {
    at: Vec4,
    colour: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    view: Mat4,
    moon: Mat4,
    eye: Vec4,
    moon_way: Vec4,
    ride: Vec4,
    lamps: [Lamp; LAMPS],
}

/// What depends on the picture's size.
struct Canvas {
    size: (u32, u32),
    many: wgpu::TextureView,
    lit: wgpu::TextureView,
    depth: wgpu::TextureView,
    develop: wgpu::BindGroup,
}

pub struct Room {
    blocks: wgpu::Buffer,
    count: u32,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    shade: wgpu::TextureView,
    shade_group: wgpu::BindGroup,
    shadow: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    develop: wgpu::RenderPipeline,
    canvas: Option<Canvas>,
}

/// Rides along with the carriage.
fn still(at: [f32; 3], size: [f32; 3], colour: [f32; 3], glow: f32) -> Block {
    Block {
        at: [at[0], at[1], at[2], 0.0],
        size: [size[0], size[1], size[2], 0.0],
        colour: [colour[0], colour[1], colour[2], glow],
    }
}

fn blocks() -> Vec<Block> {
    const WOOD: [f32; 3] = [0.35, 0.16, 0.07];
    const WALL: [f32; 3] = [0.45, 0.33, 0.22];
    const SEAT: [f32; 3] = [0.10, 0.30, 0.22];
    const STONE: [f32; 3] = [0.2, 0.2, 0.22];
    let mut all = vec![
        // The carriage: floor, ceiling, ends, and the wall around the window.
        still([0.0, -0.05, -1.5], [7.0, 0.1, 3.4], WOOD, 0.0),
        still([0.0, 2.65, -1.5], [7.0, 0.1, 3.4], WALL, 0.0),
        still([-3.5, 1.3, -1.5], [0.1, 2.7, 3.4], WALL, 0.0),
        still([3.5, 1.3, -1.5], [0.1, 2.7, 3.4], WALL, 0.0),
        still([0.0, 0.4, 0.05], [7.0, 0.8, 0.12], WOOD, 0.0),
        still([0.0, 2.45, 0.05], [7.0, 0.4, 0.12], WALL, 0.0),
        still([-2.8, 1.5, 0.05], [1.5, 1.6, 0.12], WALL, 0.0),
        still([2.8, 1.5, 0.05], [1.5, 1.6, 0.12], WALL, 0.0),
        still([0.0, 1.5, 0.04], [0.07, 1.5, 0.08], WOOD, 0.0),
        // Table, seats, two lamps.
        still([0.0, 0.78, -0.45], [1.3, 0.05, 0.8], WOOD, 0.0),
        still([-1.7, 0.4, -0.7], [0.9, 0.45, 1.2], SEAT, 0.0),
        still([1.7, 0.4, -0.7], [0.9, 0.45, 1.2], SEAT, 0.0),
        still([-2.2, 1.0, -0.7], [0.2, 1.2, 1.2], SEAT, 0.0),
        still([2.2, 1.0, -0.7], [0.2, 1.2, 1.2], SEAT, 0.0),
        still(
            [-0.45, 0.93, -0.25],
            [0.12, 0.22, 0.12],
            [1.0, 0.6, 0.25],
            2.5,
        ),
        still(
            [0.45, 0.93, -0.25],
            [0.12, 0.22, 0.12],
            [1.0, 0.6, 0.25],
            2.5,
        ),
        // The ground outside.
        still([0.0, -1.6, 100.0], [400.0, 0.2, 200.0], STONE, 0.0),
    ];

    let mut x = 0.0;
    while x < STREET {
        let mut post = still([x, 0.6, 6.0], [0.12, 4.2, 0.12], STONE, 0.0);
        let mut head = still([x, 2.8, 5.7], [0.3, 0.16, 0.7], [1.0, 0.7, 0.35], 4.0);
        post.at[3] = 1.0;
        head.at[3] = 1.0;
        all.extend([post, head]);
        x += LANTERN_STEP;
    }

    // Any fixed row of numbers from 0 to 1 does: the street is the same on every run.
    let mut seed = 7u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    for _ in 0..HOUSES {
        let deep = 13.0 + next() * 90.0;
        let tall = 3.0 + next() * next() * (6.0 + deep * 0.3);
        let grey = 0.12 + next() * 0.2;
        all.push(Block {
            at: [next() * STREET, tall / 2.0 - 1.5, deep, 1.0],
            size: [2.0 + next() * 4.0, tall, 2.0 + next() * 4.0, 1.0],
            colour: [grey, grey * 0.9, grey * (0.9 + next() * 0.5), 0.0],
        });
    }
    all
}

fn moment(size: (u32, u32), now: Moment) -> Frame {
    let sway = (now.time * 1.7).sin() * 0.012;
    let eye = vec3(sway, 1.45, -2.5);
    let moon_way = vec3(-0.35, 0.75, 0.6).normalize();
    let ride = now.time * SPEED;

    let warm = Vec3::new(1.0, 0.55, 0.25);
    let mut lamps = [Lamp::default(); LAMPS];
    for (i, x) in [-0.45, 0.45].into_iter().enumerate() {
        lamps[i] = Lamp {
            at: vec3(x, 1.15, -0.35).extend(4.5),
            colour: (warm * (0.7 + 0.8 * now.level)).extend(0.0),
        };
    }
    // The lanterns nearest to the window.
    let first = (ride / LANTERN_STEP).floor() - 2.0;
    for (i, lamp) in lamps[2..].iter_mut().enumerate() {
        *lamp = Lamp {
            at: vec3((first + i as f32) * LANTERN_STEP - ride, 2.6, 5.7).extend(16.0),
            colour: (warm * (3.0 + 5.0 * now.level)).extend(0.0),
        };
    }

    let far = Mat4::perspective_rh(
        50f32.to_radians(),
        size.0 as f32 / size.1 as f32,
        0.05,
        300.0,
    );
    let look = Mat4::look_at_rh(eye, vec3(0.0, 1.35, 0.0), Vec3::Y);
    let around = vec3(0.0, 0.0, 8.0);
    Frame {
        view: far * look,
        moon: Mat4::orthographic_rh(-24.0, 24.0, -24.0, 24.0, 0.0, 120.0)
            * Mat4::look_at_rh(around + moon_way * 60.0, around, Vec3::Y),
        eye: eye.extend(1.0),
        moon_way: moon_way.extend(0.0),
        ride: Vec4::new(ride, STREET, now.level, 0.0),
        lamps,
    }
}

fn texture(
    device: &wgpu::Device,
    size: (u32, u32),
    samples: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if samples == 1 {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

/// The pipeline's parts that differ.
struct Kind<'a> {
    corner: &'a str,
    colour: Option<(&'a str, wgpu::TextureFormat)>,
    boxes: bool,
    samples: u32,
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    kind: Kind,
) -> wgpu::RenderPipeline {
    let columns = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
    let blocks = Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Block>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &columns,
    });
    let targets = [kind.colour.map(|(_, format)| format.into())];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.corner),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(kind.corner),
            compilation_options: Default::default(),
            buffers: if kind.boxes {
                std::slice::from_ref(&blocks)
            } else {
                &[]
            },
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: kind.boxes.then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: kind.boxes.then(|| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: kind.samples,
            ..Default::default()
        },
        fragment: kind.colour.map(|(entry, _)| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Room {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("room.wgsl"));
        let shadow = pipeline(
            device,
            &shader,
            Kind {
                corner: "shadow_corner",
                colour: None,
                boxes: true,
                samples: 1,
            },
        );
        let solid = pipeline(
            device,
            &shader,
            Kind {
                corner: "corner",
                colour: Some(("colour", LIGHT)),
                boxes: true,
                samples: SAMPLES,
            },
        );
        let develop = pipeline(
            device,
            &shader,
            Kind {
                corner: "screen_corner",
                colour: Some(("develop", FORMAT)),
                boxes: false,
                samples: 1,
            },
        );

        let all = blocks();
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shade = texture(device, (SHADE_SIZE, SHADE_SIZE), 1, DEPTH);
        let shade_test = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            blocks: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("blocks"),
                contents: bytemuck::cast_slice(&all),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            count: all.len() as u32,
            frame_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &solid.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                }],
            }),
            shade_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &solid.get_bind_group_layout(1),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&shade),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&shade_test),
                    },
                ],
            }),
            frame,
            shade,
            shadow,
            solid,
            develop,
            canvas: None,
        }
    }

    fn canvas(&self, device: &wgpu::Device, size: (u32, u32)) -> Canvas {
        let lit = texture(device, size, 1, LIGHT);
        Canvas {
            size,
            many: texture(device, size, SAMPLES, LIGHT),
            depth: texture(device, size, SAMPLES, DEPTH),
            develop: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.develop.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&lit),
                }],
            }),
            lit,
        }
    }

    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        orders: &mut wgpu::CommandEncoder,
        target: &Target,
        now: Moment,
    ) {
        if self.canvas.as_ref().is_none_or(|c| c.size != target.size) {
            self.canvas = Some(self.canvas(device, target.size));
        }
        let Some(canvas) = &self.canvas else { return };
        queue.write_buffer(
            &self.frame,
            0,
            bytemuck::bytes_of(&moment(target.size, now)),
        );

        let mut pass = orders.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            depth_stencil_attachment: Some(depth_to(&self.shade, wgpu::StoreOp::Store)),
            ..Default::default()
        });
        pass.set_pipeline(&self.shadow);
        pass.set_bind_group(0, &self.shadow_group(device), &[]);
        pass.set_vertex_buffer(0, self.blocks.slice(..));
        pass.draw(0..CUBE_CORNERS, 0..self.count);
        drop(pass);

        let mut pass = orders.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("solid"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &canvas.many,
                depth_slice: None,
                resolve_target: Some(&canvas.lit),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.012,
                        g: 0.018,
                        b: 0.045,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(depth_to(&canvas.depth, wgpu::StoreOp::Discard)),
            ..Default::default()
        });
        pass.set_pipeline(&self.solid);
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, &self.shade_group, &[]);
        pass.set_vertex_buffer(0, self.blocks.slice(..));
        pass.draw(0..CUBE_CORNERS, 0..self.count);
        drop(pass);

        let mut pass = orders.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("develop"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.develop);
        pass.set_bind_group(0, &canvas.develop, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The shadow pipeline's own layout (derived from the shader) wants its own group.
    fn shadow_group(&self, device: &wgpu::Device) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.shadow.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.frame.as_entire_binding(),
            }],
        })
    }
}

fn depth_to(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(1.0),
            store,
        }),
        stencil_ops: None,
    }
}
