//! A scene's land on the card (`shaders/land.wgsl`, `shaders/plant.wgsl`): its maps, the
//! meshes of its plants, and what of both is drawn this frame.
//!
//! ```text
//!  Land ──bake──► maps ─────────────┐   (roaming: `card.rs` and `sown.rs` instead of
//!  eyes ──roam──► nodes, tiles ─────┼─►  the baked maps and the tiles sown here)
//!                                   ├─► plants near to far, then the ground ─► picture
//!                                   └─► those in the sun's reach ──────────► shadow map
//! ```
//! A scene without land has none of this.

mod bake;
mod card;
mod nodes;
mod picked;
mod pipes;
mod roam;
mod shape;
mod sown;
mod steps;

use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use self::card::Card;
pub use self::picked::Omit;

use self::nodes::{GRID, Nodes, grid};
use self::picked::near_first;
use self::pipes::Pipes;
use self::roam::{Place, Relief, Sight, Walk, away};
use self::shape::Fine;
use self::sown::{Need, Sowing, Sown, TileKey};
use self::steps::{
    ALWAYS, Brood, Choice, Draw, Drawn, Lists, NEVER, PLAIN_SLOT, SLOTS, STILL_SLOT,
};
use super::airlight::Filler;
use super::shade;
use super::store::{self, SMOOTH};
use crate::land::{Form, Land, NODE, PLANTS, Plant};
use crate::light::Sun;
use crate::meter::{Rec, Tally};
use crate::pass::shade::{Shade, Shades};
use crate::quality::Quality;
use crate::scene::Scene;
use crate::view::View;

/// Radians a head may turn between the choice of the land and the picture: 300 degrees a
/// second for a frame and a half of 90 a second is 0.09.
pub const TURNS: f32 = 0.1;
/// Bindings of group 2 as `land.wgsl` and `plant.wgsl` declare them.
const GROUNDS: u32 = 11;
const HEIGHTS: u32 = 12;
const LIE: u32 = 13;
const BROOD: u32 = 14;
const HELD: u32 = 15;
const WRAP: u32 = 16;
/// A roaming land keeps the tiles up to this many times a kind's reach.
const KEEP: f32 = 1.25;

/// Bytes from one kind's numbers to the next: the most a card asks between two.
const SLOT: u32 = 256;
/// Tiles kept on the card before those out of use are let go.
const MOST_TILES: usize = 8192;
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
    off: [i32; 2],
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
    /// The land has changed under it: drawn until it is sown anew.
    stale: bool,
}

/// Where the ground's maps come from.
enum Maps {
    Square {
        maps: [wgpu::Texture; 2],
        /// The maps' bytes until the first frame takes them to the card.
        baked: Option<Vec<Vec<u8>>>,
        relief: Relief,
    },
    Wandering(Box<(Card, Sowing)>),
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
    maps: Maps,
    group: wgpu::BindGroup,
    /// Near, mid and far mesh of each kind.
    shapes: Vec<[Shape; 3]>,
    grid: wgpu::Buffer,
    /// None where the air is clear (`Scene::air`).
    filler: Option<Filler>,
    nodes: Nodes,
    thrown: Nodes,
    tiles: BTreeMap<TileKey, Tile>,
    lists: Lists,
    omitted: Vec<Omit>,
    frame: u64,
}

/// What the scene's shader reads the maps of `land` through.
pub fn maps_code(land: &Land) -> &'static str {
    match land.wander() {
        Some(_) => include_str!("../../shaders/land_wander.wgsl"),
        None => include_str!("../../shaders/land_square.wgsl"),
    }
}

fn layout(device: &wgpu::Device, land: &Land) -> wgpu::BindGroupLayout {
    let wandering = land.wander().is_some();
    let shape = if wandering {
        wgpu::TextureViewDimension::D2Array
    } else {
        wgpu::TextureViewDimension::D2
    };
    let mut brood = store::uniform(BROOD);
    if let wgpu::BindingType::Buffer {
        has_dynamic_offset, ..
    } = &mut brood.ty
    {
        *has_dynamic_offset = true;
    }
    let flat = wgpu::TextureSampleType::Float { filterable: false };
    let mut entries = vec![
        store::uniform(GROUNDS),
        store::texture(HEIGHTS, flat, shape),
        store::texture(LIE, SMOOTH, shape),
        brood,
    ];
    if wandering {
        entries.push(store::uniform(HELD));
        entries.push(store::sampler(WRAP, wgpu::SamplerBindingType::Filtering));
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("land"),
        entries: &entries,
    })
}

/// Group 2: the land's numbers, its maps and the numbers of its kinds.
fn bound(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [numbers, broods]: [&wgpu::Buffer; 2],
    maps: &Maps,
) -> wgpu::BindGroup {
    let (textures, card) = match maps {
        Maps::Square { maps, .. } => (maps, None),
        Maps::Wandering(wandering) => (&wandering.0.maps, Some(&wandering.0)),
    };
    let views = textures.each_ref().map(crate::pass::whole);
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    let brood = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer: broods,
        offset: 0,
        size: wgpu::BufferSize::new(size_of::<Brood>() as u64),
    });
    let mut entries = vec![
        entry(GROUNDS, numbers.as_entire_binding()),
        entry(HEIGHTS, wgpu::BindingResource::TextureView(&views[0])),
        entry(LIE, wgpu::BindingResource::TextureView(&views[1])),
        entry(BROOD, brood),
    ];
    if let Some(card) = card {
        entries.push(entry(HELD, card.rects.as_entire_binding()));
        entries.push(entry(WRAP, wgpu::BindingResource::Sampler(&card.sampler)));
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("land"),
        layout,
        entries: &entries,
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
    super::filled(device, "land", bytes, usage)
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

impl Maps {
    fn new(device: &wgpu::Device, land: &Land) -> Self {
        if let Some(core) = land.wander() {
            let card = Card::new(device, core.clone());
            return Self::Wandering(Box::new((card, Sowing::default())));
        }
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
        Self::Square {
            maps,
            baked: Some(baked),
            relief: Relief::new(land),
        }
    }

    /// The coarsest level.
    fn top(&self) -> u32 {
        match self {
            Self::Square { relief, .. } => relief.top(),
            Self::Wandering(wandering) => wandering.0.top(),
        }
    }

    /// The finest level drawn when `least` is the finest the quality asks for.
    fn base(&self, least: u32) -> u32 {
        match self {
            Self::Square { relief, .. } => least.min(relief.top()),
            Self::Wandering(wandering) => wandering.0.base(least),
        }
    }

    /// The nodes of ground that `wanted` asks for.
    fn nodes(
        &self,
        land: &Land,
        (head, base, origin): (Vec2, u32, Vec2),
        wanted: impl Fn(Vec3, Vec3) -> bool,
        out: &mut Vec<[f32; 4]>,
    ) {
        match self {
            Self::Square { relief, .. } => {
                let walk = Walk {
                    land,
                    relief,
                    head,
                    base,
                    wanted,
                };
                walk.nodes(relief.top(), 0, 0, out);
            }
            Self::Wandering(wandering) => wandering.0.nodes(head, base, origin, wanted, out),
        }
    }
}

/// Metres to a side of a kind's tiles: small enough that a mesh is not drawn far beyond
/// its distances.
fn tile_size(plant: &Plant) -> f32 {
    (plant.reach / 12.0).clamp(8.0, 64.0)
}

impl Grounds {
    /// `shader` is the scene's whole module, `frame` the layout of group 0.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        scene: &dyn Scene,
        land: &Land,
        samples: u32,
    ) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = layout(device, land);
        let lined = |second: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("land"),
                bind_group_layouts: &[Some(frame), Some(second), Some(&layout)],
                immediate_size: 0,
            })
        };
        let cast = Pipes::new(device, shader, &lined(&shade::from_layout(device)), true, 1);
        let maps_layout = shade::layout(device);
        let filler = (scene.air() > 0.0)
            .then(|| Filler::new(device, shader, [frame, &maps_layout, &layout]));
        let lined = lined(&maps_layout);

        let maps = Maps::new(device, land);
        let numbers = store::buffer(device, size_of::<Numbers>());
        let broods = store::buffer(device, (PLANTS as u32 * SLOTS * SLOT) as usize);
        let group = bound(device, &layout, [&numbers, &broods], &maps);

        let mut mirrors: Vec<f32> = scene.waters().iter().map(|w| w.at.y).collect();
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
            filler,
            nodes: Nodes::new(device),
            thrown: Nodes::new(device),
            tiles: BTreeMap::new(),
            lists: Lists::default(),
            omitted: Vec::new(),
            frame: 0,
            land: land.clone(),
        };
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(grounds),
        }
    }

    pub fn omit(&mut self, parts: &[Omit]) {
        self.omitted = parts.to_vec();
    }

    /// Whether a tile of kind `kind`, `far` metres away, is left out.
    fn omits(&self, kind: usize, far: f32) -> bool {
        self.omitted.iter().any(|part| match *part {
            Omit::Ground => false,
            Omit::Kind(k) => k == kind,
            Omit::Beyond(most) => far > most && self.land.plants()[kind].form.tree(),
        })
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
        (sun, shades): (&Sun, &Shades),
        quality: &Quality,
    ) {
        self.frame += 1;
        let eyes = views.len().max(1) as f32;
        let head = views.iter().map(|v| v.at).sum::<Vec3>() / eyes;
        let origin = self.origin();
        self.bring(device, queue, Vec2::new(head.x, head.z) + origin);
        // A headset's head turns on after this choice (`Stage::late`); a window's eye does not.
        let slack = if views.len() > 1 { TURNS } else { 0.0 };
        let wider = |view: &View| View {
            lens: view.lens.wider(slack),
            ..*view
        };
        let seen: Vec<_> = views.iter().map(|view| wider(view).matrix()).collect();
        let choice = Choice {
            head: Vec2::new(head.x, head.z) + origin,
            origin,
            sight: Sight::new(&seen, &self.mirrors),
            sun,
            near: Sight::new(&[shades.near], &[]),
            far: shades
                .far
                .map(|(map, reach)| (Sight::new(&[map], &[]), reach)),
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

    /// Where the pictures' zero lies in the world (`Land::shift`).
    fn origin(&self) -> Vec2 {
        let origin = self.land.wander().map(|core| core.origin());
        origin.unwrap_or_default().as_vec2()
    }

    /// Takes to the card what of the maps and tiles has come since the last frame.
    fn bring(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, head: Vec2) {
        match &mut self.maps {
            Maps::Square { maps, baked, .. } => {
                let Some(lie) = baked.take() else { return };
                upload(
                    queue,
                    &maps[0],
                    0,
                    bytemuck::cast_slice(self.land.heights()),
                );
                for (level, texels) in lie.iter().enumerate() {
                    upload(queue, &maps[1], level as u32, texels);
                }
            }
            Maps::Wandering(wandering) => {
                let (card, sowing) = &mut **wandering;
                card.take(queue, head);
                let reaches = |(kind, x, z): TileKey, [low, high]: [Vec2; 2]| {
                    let size = tile_size(&self.land.plants()[kind]);
                    let room = 2.0 * card.core().cell();
                    let from = Vec2::new(x as f32, z as f32) * size - room;
                    from.cmple(high).all() && (from + size + 2.0 * room).cmpge(low).all()
                };
                let changed = sowing.changed(card.core()).to_vec();
                if !changed.is_empty() {
                    for (&key, tile) in &mut self.tiles {
                        tile.stale |= changed.iter().any(|&rect| reaches(key, rect));
                    }
                }
                for sown in sowing.take(reaches) {
                    let Sown {
                        key,
                        places,
                        heights,
                        stale,
                    } = sown;
                    let mut tile = Tile::new(device, &places, heights);
                    (tile.used, tile.stale) = (self.frame, stale);
                    self.tiles.insert(key, tile);
                }
            }
        }
    }

    fn base(&self, leaves: f32) -> u32 {
        self.maps.base(u32::from(leaves < FEW))
    }

    fn tell(&self, queue: &wgpu::Queue, head: Vec3, choice: &Choice) {
        let numbers = Numbers {
            head,
            r0: roam::RANGE * self.land.cell() * NODE as f32,
            sun_about: choice.sun.about,
            sun_reach: choice.far.as_ref().map_or(choice.sun.radius, |far| far.1),
            half: self.land.half(),
            cell: self.land.cell(),
            side: self.land.side() as f32,
            levels: self.maps.top() as f32,
            base: self.base(choice.leaves) as f32,
            samples: self.samples,
            off: (choice.origin / self.land.cell())
                .round()
                .as_ivec2()
                .to_array(),
        };
        queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));

        let plants = self.land.plants().iter().zip(&choice.drawn);
        for (kind, (plant, drawn)) in plants.enumerate() {
            let number = kind as u32;
            let steps = drawn.steps.iter().map(|s| (s.come, s.go));
            let slots = steps.enumerate().map(|(i, over)| (i as u32, over));
            let plain = [PLAIN_SLOT, STILL_SLOT].map(|slot| (slot, (ALWAYS, NEVER)));
            for (slot, over) in slots.chain(plain) {
                let mut brood = drawn.brood(plant, number, over);
                if slot == STILL_SLOT {
                    // Its map stands for many frames: no wind in it.
                    brood = brood.stilled();
                }
                let at = (number * SLOTS + slot) * SLOT;
                queue.write_buffer(&self.broods, u64::from(at), bytemuck::bytes_of(&brood));
            }
        }
    }

    /// The nodes the eyes see, and those under the sun's map.
    fn walk(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, choice: &Choice) {
        let from = (choice.head, self.base(choice.leaves), choice.origin);
        let mut seen = Vec::new();
        let sees = |low, high| choice.sight.sees(low, high);
        self.maps.nodes(&self.land, from, sees, &mut seen);
        let head = choice.head - choice.origin;
        near_first(&mut seen, head, self.land.cell());
        self.nodes.fill(device, queue, &seen);

        let mut thrown = Vec::new();
        let lit = |low, high| choice.near.sees(low, high);
        self.maps.nodes(&self.land, from, lit, &mut thrown);
        self.thrown.fill(device, queue, &thrown);
    }

    /// The tile `key` of `size` metres, `far` metres away: sown at once where the land is
    /// a square, else asked of its threads and None until it comes.
    fn tile(
        &mut self,
        device: &wgpu::Device,
        key @ (kind, x, z): TileKey,
        size: f32,
        (far, need): (f32, Need),
    ) -> Option<&mut Tile> {
        if let Maps::Wandering(wandering) = &mut self.maps {
            if self.tiles.get(&key).is_none_or(|tile| tile.stale) {
                wandering.1.want(key, far, size, need);
            }
            return self.tiles.get_mut(&key);
        }
        let (land, corner) = (&self.land, Vec2::new(x as f32, z as f32) * size);
        Some(self.tiles.entry(key).or_insert_with(|| {
            let plant = land.plants()[kind];
            let (places, heights) = roam::sow(land, kind, &plant, corner, size);
            Tile::new(device, &places, heights)
        }))
    }

    /// The tiles of every kind within its reach.
    fn gather(&mut self, device: &wgpu::Device, choice: &Choice) {
        let mut lists = Lists::default();
        for (kind, drawn) in choice.drawn.iter().enumerate() {
            let plant = self.land.plants()[kind];
            let size = tile_size(&plant);
            let edge = self.land.half();
            // A roaming land sows a tile ahead of its reach: it is there when it shows.
            let ahead = match self.maps {
                Maps::Square { .. } => drawn.reach,
                Maps::Wandering(_) => drawn.reach + size,
            };
            let low = (choice.head - ahead).max(Vec2::splat(-edge));
            let high = (choice.head + ahead).min(Vec2::splat(edge));
            let (from, to) = ((low / size).floor(), (high / size).ceil());
            for z in from.y as i32..to.y as i32 {
                for x in from.x as i32..to.x as i32 {
                    let corner = Vec2::new(x as f32, z as f32) * size;
                    let square = (corner, corner + size);
                    let far = away(choice.head, square.0, square.1);
                    if far >= ahead || self.omits(kind, far) {
                        continue;
                    }
                    let need = if far < drawn.reach {
                        Need::Now
                    } else {
                        Need::Ahead
                    };
                    let frame = self.frame;
                    let Some(tile) = self.tile(device, (kind, x, z), size, (far, need)) else {
                        continue;
                    };
                    if need == Need::Ahead {
                        continue;
                    }
                    tile.used = frame;
                    lists.add(choice, kind, &plant, square, tile);
                }
            }
        }
        // Near first: what lies behind is then not shaded at all.
        lists.seen.sort_by(|a, b| a.far.total_cmp(&b.far));
        self.lists = lists;
        self.settle(choice);
    }

    /// Lets go of tiles out of use; a roaming land asks for the missing ones and says
    /// whether all in sight is there.
    fn settle(&mut self, choice: &Choice) {
        if let Maps::Wandering(wandering) = &mut self.maps {
            let (card, sowing) = &mut **wandering;
            let sown = sowing.ask(card.core(), self.land.plants());
            card.core().say_complete(card.whole() && sown);
            let plants = self.land.plants();
            self.tiles.retain(|&(kind, x, z), _| {
                let size = tile_size(&plants[kind]);
                let corner = Vec2::new(x as f32, z as f32) * size;
                away(choice.head, corner, corner + size) < choice.drawn[kind].reach * KEEP + size
            });
        }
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
        let omitted = self.omitted.iter().any(|p| matches!(p, Omit::Ground));
        if nodes.count == 0 || omitted {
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

    /// What throws the far shadows; groups 0 and 1 are bound.
    pub fn cast_far(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally) {
        pass.set_pipeline(&self.cast.plants);
        self.draw_plants(pass, tally, &self.lists.cast_far);
    }

    /// Fills the air of `maps` with light.
    pub fn breathe(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        maps: &Shade,
    ) {
        if let Some(filler) = &self.filler {
            let groups = [frame, &maps.airless, &self.group];
            filler.run(device, rec, groups, (&maps.air, maps.spare()));
        }
    }

    /// Whether all the land in sight is there.
    pub fn whole(&self) -> bool {
        self.land.wander().is_none_or(|core| core.complete())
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
            stale: false,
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
