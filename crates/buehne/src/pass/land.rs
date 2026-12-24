//! A scene's land on the card (`shaders/land.wgsl`, `shaders/plant.wgsl`): its maps, the
//! meshes of its plants, and what of both is drawn this frame.
//!
//! ```text
//!  Land ──bake──► maps ─────────────┐
//!  eyes ──roam──► nodes, tiles ─────┼─► plants near to far, then the ground ─► picture
//!                                   └─► those in the sun's reach ──────────► shadow map
//! ```
//! A scene without land has none of this.

mod bake;
mod pipes;
mod roam;
mod shape;
mod steps;

use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use wgpu::util::DeviceExt;

use self::pipes::Pipes;
use self::roam::{Place, Relief, Sight, Walk, away};
use self::shape::Fine;
use self::steps::{ALWAYS, Brood, Choice, Draw, Drawn, Lists, NEVER, PLAIN_SLOT, SLOTS};
use super::shade;
use super::store::{self, SMOOTH};
use crate::land::{Form, Land, NODE, PLANTS};
use crate::light::Sun;
use crate::meter::Tally;
use crate::quality::Quality;
use crate::scene::Water;
use crate::view::View;

/// Radians a head may turn between the choice of the land and the picture: 300 degrees a
/// second for a frame and a half of 90 a second is 0.09.
const TURNS: f32 = 0.1;
/// Bindings of group 2 as `land.wgsl` and `plant.wgsl` declare them.
const GROUNDS: u32 = 11;
const HEIGHTS: u32 = 12;
const LIE: u32 = 13;
const BROOD: u32 = 14;

/// Bytes from one kind's numbers to the next: the most a card asks between two.
const SLOT: u32 = 256;
/// Tiles kept on the card before those out of use are let go.
const MOST_TILES: usize = 8192;
/// Indices of a node's grid.
const GRID: u32 = NODE * NODE * 6;
/// Below this share of leaves the finest ground is left out.
const FEW: f32 = 0.2;

/// `Grounds` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    head: Vec3,
    r0: f32,
    sun_about: Vec3,
    sun_reach: f32,
    half: f32,
    cell: f32,
    side: f32,
    levels: f32,
    base: f32,
    samples: u32,
    pad: [f32; 2],
}

/// A mesh on the card.
struct Shape {
    corners: wgpu::Buffer,
    order: wgpu::Buffer,
    indices: u32,
}

/// The places of one kind in one square.
struct Tile {
    /// None where nothing grows.
    places: Option<wgpu::Buffer>,
    ranks: Vec<f32>,
    /// Lowest and highest ground among them.
    heights: [f32; 2],
    used: u64,
}

/// The nodes of ground of one list.
struct Nodes {
    buffer: wgpu::Buffer,
    count: u32,
}

/// Which picture is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pictured {
    Straight,
    /// One that water mirrors: one sample a pixel, plainer plants, only trees.
    Mirrored,
}

pub struct Grounds {
    land: Land,
    /// The levels of the waters that mirror it.
    mirrors: Vec<f32>,
    shader: wgpu::ShaderModule,
    lined: wgpu::PipelineLayout,
    pipes: Pipes,
    mirror: Option<Pipes>,
    cast: Pipes,
    samples: u32,
    numbers: wgpu::Buffer,
    broods: wgpu::Buffer,
    maps: [wgpu::Texture; 2],
    group: wgpu::BindGroup,
    /// The maps' bytes until the first frame takes them to the card.
    baked: Option<Vec<Vec<u8>>>,
    relief: Relief,
    /// Near, mid and far mesh of each kind.
    shapes: Vec<[Shape; 3]>,
    grid: wgpu::Buffer,
    nodes: Nodes,
    thrown: Nodes,
    tiles: BTreeMap<(usize, i32, i32), Tile>,
    lists: Lists,
    frame: u64,
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let two = wgpu::TextureViewDimension::D2;
    let mut brood = store::uniform(BROOD);
    if let wgpu::BindingType::Buffer {
        has_dynamic_offset, ..
    } = &mut brood.ty
    {
        *has_dynamic_offset = true;
    }
    let flat = wgpu::TextureSampleType::Float { filterable: false };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("land"),
        entries: &[
            store::uniform(GROUNDS),
            store::texture(HEIGHTS, flat, two),
            store::texture(LIE, SMOOTH, two),
            brood,
        ],
    })
}

/// Group 2: the land's numbers, its maps and the numbers of its kinds.
fn bound(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [numbers, broods]: [&wgpu::Buffer; 2],
    maps: &[wgpu::Texture; 2],
) -> wgpu::BindGroup {
    let views = maps.each_ref().map(crate::pass::whole);
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    let brood = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer: broods,
        offset: 0,
        size: wgpu::BufferSize::new(size_of::<Brood>() as u64),
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("land"),
        layout,
        entries: &[
            entry(GROUNDS, numbers.as_entire_binding()),
            entry(HEIGHTS, wgpu::BindingResource::TextureView(&views[0])),
            entry(LIE, wgpu::BindingResource::TextureView(&views[1])),
            entry(BROOD, brood),
        ],
    })
}

fn map(
    device: &wgpu::Device,
    side: u32,
    levels: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("land"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, bytes: &[u8]) {
    let size = texture.size();
    let side = (size.width >> level).max(1);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: Default::default(),
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side * 4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
    );
}

fn filled(device: &wgpu::Device, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("land"),
        contents: bytes,
        usage,
    })
}

fn shapes(device: &wgpu::Device, form: Form) -> [Shape; 3] {
    [Fine::Near, Fine::Mid, Fine::Far].map(|fine| {
        let model = shape::model(form, fine);
        Shape {
            corners: filled(
                device,
                bytemuck::cast_slice(&model.corners),
                wgpu::BufferUsages::VERTEX,
            ),
            order: filled(
                device,
                bytemuck::cast_slice(&model.order),
                wgpu::BufferUsages::INDEX,
            ),
            indices: model.order.len() as u32,
        }
    })
}

/// The indices of a node's 17 by 17 corners, every square cut from (0, 0) to (1, 1).
fn grid() -> Vec<u32> {
    let row = NODE + 1;
    let squares = (0..NODE * NODE).map(|i| i / NODE * row + i % NODE);
    squares
        .flat_map(|a| [a, a + row, a + row + 1, a, a + row + 1, a + 1])
        .collect()
}

fn empty_nodes(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("land nodes"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Nodes {
    fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: empty_nodes(device, 4096),
            count: 0,
        }
    }

    fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, nodes: &[[f32; 4]]) {
        let bytes: &[u8] = bytemuck::cast_slice(nodes);
        if bytes.len() as u64 > self.buffer.size() {
            self.buffer = empty_nodes(device, (bytes.len() as u64).next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, bytes);
        self.count = nodes.len() as u32;
    }
}

impl Grounds {
    /// `shader` is the scene's whole module, `frame` the layout of group 0.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        land: &Land,
        waters: &[Water],
        samples: u32,
    ) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = layout(device);
        let lined = |second: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("land"),
                bind_group_layouts: &[Some(frame), Some(second), Some(&layout)],
                immediate_size: 0,
            })
        };
        let cast = Pipes::new(device, shader, &lined(&shade::from_layout(device)), true, 1);
        let lined = lined(&shade::layout(device));

        let side = land.side();
        let baked = bake::lie(land);
        let maps = [
            map(device, side, 1, wgpu::TextureFormat::R32Float),
            map(
                device,
                side,
                baked.len() as u32,
                wgpu::TextureFormat::Rgba8Unorm,
            ),
        ];
        let numbers = store::buffer(device, size_of::<Numbers>());
        let broods = store::buffer(device, (PLANTS as u32 * SLOTS * SLOT) as usize);
        let group = bound(device, &layout, [&numbers, &broods], &maps);

        let mut mirrors: Vec<f32> = waters.iter().map(|w| w.at.y).collect();
        mirrors.dedup();
        let grounds = Self {
            mirror: (!mirrors.is_empty()).then(|| Pipes::new(device, shader, &lined, false, 1)),
            pipes: Pipes::new(device, shader, &lined, false, samples),
            mirrors,
            shader: shader.clone(),
            lined,
            cast,
            samples,
            numbers,
            broods,
            maps,
            group,
            baked: Some(baked),
            relief: Relief::new(land),
            shapes: land
                .plants()
                .iter()
                .map(|p| shapes(device, p.form))
                .collect(),
            grid: filled(
                device,
                bytemuck::cast_slice(&grid()),
                wgpu::BufferUsages::INDEX,
            ),
            nodes: Nodes::new(device),
            thrown: Nodes::new(device),
            tiles: BTreeMap::new(),
            lists: Lists::default(),
            frame: 0,
            land: land.clone(),
        };
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(grounds),
        }
    }

    pub fn refine(&mut self, device: &wgpu::Device, samples: u32) {
        if self.samples != samples {
            self.samples = samples;
            self.pipes = Pipes::new(device, &self.shader, &self.lined, false, samples);
        }
    }

    /// Chooses what this frame draws, once for all `views`, and writes its numbers.
    pub fn roam(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        views: &[View],
        sun: &Sun,
        quality: &Quality,
    ) {
        if let Some(lie) = self.baked.take() {
            upload(
                queue,
                &self.maps[0],
                0,
                bytemuck::cast_slice(self.land.heights()),
            );
            for (level, texels) in lie.iter().enumerate() {
                upload(queue, &self.maps[1], level as u32, texels);
            }
        }
        self.frame += 1;
        let eyes = views.len().max(1) as f32;
        let head = views.iter().map(|v| v.at).sum::<Vec3>() / eyes;
        // A headset's head turns on after this choice (`Stage::late`); a window's eye does not.
        let slack = if views.len() > 1 { TURNS } else { 0.0 };
        let wider = |view: &View| View {
            lens: view.lens.wider(slack),
            ..*view
        };
        let seen: Vec<_> = views.iter().map(|view| wider(view).matrix()).collect();
        let choice = Choice {
            head: Vec2::new(head.x, head.z),
            sight: Sight::new(&seen, &self.mirrors),
            sun,
            leaves: quality.leaves,
            drawn: self
                .land
                .plants()
                .iter()
                .map(|p| Drawn::new(p, quality.leaves))
                .collect(),
        };
        self.tell(queue, head, &choice);
        self.walk(device, queue, &choice);
        self.gather(device, &choice);
    }

    fn base(&self, leaves: f32) -> u32 {
        u32::from(leaves < FEW).min(self.relief.top())
    }

    fn tell(&self, queue: &wgpu::Queue, head: Vec3, choice: &Choice) {
        let numbers = Numbers {
            head,
            r0: roam::RANGE * self.land.cell() * NODE as f32,
            sun_about: choice.sun.about,
            sun_reach: choice.sun.radius,
            half: self.land.half(),
            cell: self.land.cell(),
            side: self.land.side() as f32,
            levels: self.relief.top() as f32,
            base: self.base(choice.leaves) as f32,
            samples: self.samples,
            pad: [0.0; 2],
        };
        queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));

        let plants = self.land.plants().iter().zip(&choice.drawn);
        for (kind, (plant, drawn)) in plants.enumerate() {
            let number = kind as u32;
            let steps = drawn.steps.iter().map(|s| (s.come, s.go));
            let slots = steps.enumerate().map(|(i, over)| (i as u32, over));
            for (slot, over) in slots.chain([(PLAIN_SLOT, (ALWAYS, NEVER))]) {
                let brood = drawn.brood(plant, number, over);
                let at = (number * SLOTS + slot) * SLOT;
                queue.write_buffer(&self.broods, u64::from(at), bytemuck::bytes_of(&brood));
            }
        }
    }

    /// The nodes the eyes see, and those under the sun's map.
    fn walk(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, choice: &Choice) {
        let base = self.base(choice.leaves);
        let top = self.relief.top();
        let mut seen = Vec::new();
        let walk = Walk {
            land: &self.land,
            relief: &self.relief,
            head: choice.head,
            base,
            wanted: |low, high| choice.sight.sees(low, high),
        };
        walk.nodes(top, 0, 0, &mut seen);
        self.nodes.fill(device, queue, &seen);

        let about = Vec2::new(choice.sun.about.x, choice.sun.about.z);
        let mut thrown = Vec::new();
        let walk = Walk {
            land: &self.land,
            relief: &self.relief,
            head: choice.head,
            base,
            wanted: |low: Vec3, high: Vec3| {
                let (low, high) = (Vec2::new(low.x, low.z), Vec2::new(high.x, high.z));
                away(about, low, high) < choice.sun.radius * 1.5
            },
        };
        walk.nodes(top, 0, 0, &mut thrown);
        self.thrown.fill(device, queue, &thrown);
    }

    /// The tiles of every kind within its reach, sown where they are new.
    fn gather(&mut self, device: &wgpu::Device, choice: &Choice) {
        let mut lists = Lists::default();
        for (kind, drawn) in choice.drawn.iter().enumerate() {
            let plant = self.land.plants()[kind];
            // Small enough that a mesh is not drawn far beyond its distances.
            let size = (plant.reach / 12.0).clamp(8.0, 64.0);
            let edge = self.land.half();
            let low = (choice.head - drawn.reach).max(Vec2::splat(-edge));
            let high = (choice.head + drawn.reach).min(Vec2::splat(edge));
            let (from, to) = ((low / size).floor(), (high / size).ceil());
            for z in from.y as i32..to.y as i32 {
                for x in from.x as i32..to.x as i32 {
                    let corner = Vec2::new(x as f32, z as f32) * size;
                    let square = (corner, corner + size);
                    if away(choice.head, square.0, square.1) >= drawn.reach {
                        continue;
                    }
                    let (land, frame) = (&self.land, self.frame);
                    let tile = self.tiles.entry((kind, x, z)).or_insert_with(|| {
                        let (places, heights) = roam::sow(land, kind, &plant, corner, size);
                        Tile::new(device, &places, heights)
                    });
                    tile.used = frame;
                    lists.add(choice, kind, &plant, square, tile);
                }
            }
        }
        // Near first: what lies behind is then not shaded at all.
        lists.seen.sort_by(|a, b| a.far.total_cmp(&b.far));
        self.lists = lists;
        if self.tiles.len() > MOST_TILES {
            let frame = self.frame;
            self.tiles.retain(|_, tile| tile.used == frame);
        }
    }

    fn draw_plants(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, list: &[Draw]) {
        for draw in list {
            let shape = &self.shapes[draw.kind][draw.fine as usize];
            let at = (draw.kind as u32 * SLOTS + draw.slot) * SLOT;
            pass.set_bind_group(2, &self.group, &[at]);
            pass.set_vertex_buffer(0, shape.corners.slice(..));
            pass.set_vertex_buffer(1, draw.places.slice(..));
            pass.set_index_buffer(shape.order.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..shape.indices, 0, 0..draw.count);
            tally.draw(u64::from(shape.indices / 3), u64::from(draw.count));
        }
    }

    fn draw_ground(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, nodes: &Nodes) {
        if nodes.count == 0 {
            return;
        }
        pass.set_bind_group(2, &self.group, &[0]);
        pass.set_vertex_buffer(0, nodes.buffer.slice(..));
        pass.set_index_buffer(self.grid.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..GRID, 0, 0..nodes.count);
        tally.draw(u64::from(GRID / 3), u64::from(nodes.count));
    }

    /// The plants, then the ground behind them; groups 0 and 1 are bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, pictured: Pictured) {
        let (pipes, list) = match (pictured, &self.mirror) {
            (Pictured::Straight, _) => (&self.pipes, &self.lists.seen),
            (Pictured::Mirrored, Some(mirror)) => (mirror, &self.lists.mirrored),
            (Pictured::Mirrored, None) => return,
        };
        pass.set_pipeline(&pipes.plants);
        self.draw_plants(pass, tally, list);
        pass.set_pipeline(&pipes.ground);
        self.draw_ground(pass, tally, &self.nodes);
    }

    /// What throws shadows; groups 0 and 1 are bound.
    pub fn cast(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally) {
        pass.set_pipeline(&self.cast.plants);
        self.draw_plants(pass, tally, &self.lists.cast);
        pass.set_pipeline(&self.cast.ground);
        self.draw_ground(pass, tally, &self.thrown);
    }
}

impl Tile {
    fn new(device: &wgpu::Device, places: &[Place], heights: [f32; 2]) -> Self {
        let buffer = (!places.is_empty()).then(|| {
            filled(
                device,
                bytemuck::cast_slice(places),
                wgpu::BufferUsages::VERTEX,
            )
        });
        Self {
            places: buffer,
            ranks: places.iter().map(|p| p.rank).collect(),
            heights,
            used: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_fit_the_shader() {
        assert_eq!(size_of::<Numbers>(), 64);
        assert_eq!(size_of::<Brood>(), 80);
        let lists = PLANTS as u32 * SLOTS * SLOT;
        assert!(size_of::<Brood>() as u32 <= SLOT && lists <= 65_536);
        assert_eq!(grid().len() as u32, GRID);
    }
}
