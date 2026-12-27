//! The carriage: a wall of dark wood with framed windows, a table, a lamp, curtains, and the
//! room around them for who looks about. The passenger's eyes are at the origin and look out
//! along -z.
//!
//! ```text
//!   seen from the end          ceiling
//!                      |window             back| wall
//!                      |wall    eyes   _   with| door
//!                      |  table  o    | |      |
//!                      |    |    bench|_|      |
//!                          floor
//!
//!   along the train    [ bay ][ bay ][ bay ][ bay ][ bay ]    all alike, `APART` long
//!                                    + table               what stands only here
//!                     end                                end  doors, end walls, runner
//! ```
//!
//! Nothing here ever moves, so everything of one make is one mesh, and how open each corner
//! lies is worked out once (`open.rs`).

mod room;
mod table;
mod window;

pub(super) use table::CUP;

use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use super::build::{Look, Looks, aboard, at};
use super::world::CARRIAGE;
use crate::light::{Lamp, kelvin};
use crate::mesh::{Corner, Mesh, hash};
use crate::open::settle;
use crate::props::{Layer, Props, Thing};
use crate::sound::Sound;

/// The window, and how far one is from the next.
pub const WINDOW: Vec2 = vec2(3.3, 1.62);
const APART: f32 = 4.2;
/// Where the wall stands.
pub const WALL: f32 = -1.8;
/// How deep it is: its front stands before `WALL` by this.
const THICK: f32 = 0.1;

const OAK: Vec3 = vec3(0.16, 0.075, 0.036);
const BRASS: Vec3 = vec3(0.78, 0.52, 0.22);
const DARK: Vec3 = vec3(0.02, 0.018, 0.018);
/// Where the lamp on the table stands.
const LAMP: Vec3 = vec3(1.08, table::TOP, -1.45);
/// The bays without the passenger's, in steps from it.
const OTHERS: [f32; 4] = [-2.0, -1.0, 1.0, 2.0];

/// The floor's top and the ceiling's underside.
const FLOOR: f32 = -1.68;
const CEILING: f32 = 1.72;
/// Where the wall behind the passenger stands, and the end walls to each side.
const BACK: f32 = 1.5;
const ENDS: f32 = APART * 2.5;
/// How far long pieces run into the end walls, past their own cut edges.
const INTO: f32 = 0.15;
/// Light thrown back under the table and along the carriage, as a faint glow of what it
/// falls on: no lamp is spent on it.
const BOUNCE: f32 = 0.07;
/// Metres that large faces are cut to: so near a thing's foot its dark can be seen. The
/// second for what the passenger sees from afar.
const FINE: f32 = 0.1;
const FAR: f32 = 0.25;

/// What a piece is made of: all pieces of one make are one mesh.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Make {
    Curtain,
    /// The lamp's shade: glows with the bass.
    Shade,
    China,
    Tea,
    /// Books, paper, rubber, painted things.
    Plain,
    /// The table's top.
    Board,
    Brass,
    /// Polished wood of the window's wall.
    Oak,
    Velvet,
    Carpet,
    Planks,
    /// Brass of the room behind.
    Dull,
    /// The glass of the ceiling's lamps.
    Dome,
    /// Wood of the room behind: too rough to mirror anything of the world outside.
    Timber,
}

impl Make {
    /// In the order they are drawn: what stands before the rest goes first, so that little is
    /// lit that is covered afterwards.
    const ALL: [Self; 14] = [
        Self::Curtain,
        Self::Shade,
        Self::China,
        Self::Tea,
        Self::Plain,
        Self::Board,
        Self::Brass,
        Self::Oak,
        Self::Velvet,
        Self::Carpet,
        Self::Planks,
        Self::Dull,
        Self::Dome,
        Self::Timber,
    ];

    /// The colour is painted on the mesh.
    fn thing(self, by: Affine3A) -> Thing {
        let thing = aboard(by, Vec3::ONE);
        match self {
            Self::Oak => thing.rough(0.36).look(Look::Planed),
            Self::Board => thing.rough(0.14).look(Look::Planed),
            Self::Timber => thing.rough(1.0).look(Look::Planed),
            Self::Planks => thing.rough(1.0).look(Look::Planed).glow(BOUNCE),
            Self::Brass => thing.rough(0.24).metal(1.0),
            Self::Dull => thing.rough(1.0).metal(1.0),
            Self::China => thing.rough(0.16),
            Self::Tea => thing.rough(0.05),
            Self::Plain => thing.rough(0.6),
            Self::Curtain => thing.rough(0.85).look(Look::Cloth),
            Self::Velvet => thing.rough(1.0),
            Self::Carpet => thing.rough(1.0).glow(BOUNCE),
            Self::Shade => thing.rough(0.6).glow(0.55).look(Look::Low),
            Self::Dome => thing.rough(1.0).glow(0.3),
        }
    }

    fn layer(self) -> Layer {
        // The shade lets its lamp's light out below: no shadow of its own. Nothing shines on
        // the room behind so that its shadow would be seen; what light it keeps out, the
        // boxes around it do as well (`room::ends`).
        if self == Self::Shade || self.behind() {
            Layer::Bare
        } else {
            Layer::Solid
        }
    }

    /// Belongs to the room behind the passenger.
    fn behind(self) -> bool {
        matches!(
            self,
            Self::Velvet | Self::Carpet | Self::Planks | Self::Dull | Self::Dome | Self::Timber
        )
    }

    /// Its meshes are large and flat: cut small, they show what is dark on them.
    fn large(self) -> bool {
        self.behind() || matches!(self, Self::Oak | Self::Board)
    }
}

/// Which way the grain of a piece of wood runs; told to the shader in `uv`.
#[derive(Clone, Copy)]
enum Grain {
    /// Along the train.
    Along,
    Up,
    /// From wall to wall.
    Deep,
    /// As the mesh says: a moulding's sides (`shape::moulding`).
    Own,
}

/// Whether a passenger, leaning as far as a seat allows, can see a corner's side.
fn seen(corner: &Corner) -> bool {
    const LEAN: f32 = 0.8;
    corner.normal.dot(-corner.at) > -LEAN
}

/// How finely rounds and folds are made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Detail {
    /// Of the passenger's own bay.
    Near,
    /// Of the others: seen at a slant, or by turning around.
    Far,
}

/// Pieces put together, by what they are made of.
struct Kit {
    meshes: Vec<Mesh>,
    detail: Detail,
    pieces: u32,
}

impl Kit {
    fn new(detail: Detail) -> Self {
        Self {
            meshes: vec![Mesh::default(); Make::ALL.len()],
            detail,
            pieces: 0,
        }
    }

    /// Of `near` pieces of a round, as many as it gets here.
    fn steps(&self, near: u32) -> u32 {
        match self.detail {
            Detail::Near => near,
            Detail::Far => (near / 3).max(1),
        }
    }

    fn add(&mut self, make: Make, mesh: &Mesh, by: Affine3A, tint: Vec3) {
        self.meshes[make as usize].join(mesh, by, tint);
    }

    /// Wood: every piece is cut from another place of the tree.
    fn wood(&mut self, make: Make, mesh: &Mesh, by: Affine3A, tint: Vec3, grain: Grain) {
        let wood = &mut self.meshes[make as usize];
        let first = wood.corners.len();
        wood.join(mesh, by, tint);
        self.pieces += 1;
        let seed = hash(self.pieces as f32);
        for corner in &mut wood.corners[first..] {
            corner.uv = match grain {
                Grain::Along => vec2(0.0, seed),
                Grain::Up => vec2(1.0, seed),
                Grain::Deep => vec2(2.0, seed),
                Grain::Own => vec2(corner.uv.x, seed),
            };
        }
    }

    /// All of it as one mesh, `bays` further along the train: to stand in another's light.
    fn whole(&self, bays: f32) -> Mesh {
        let mut whole = Mesh::default();
        for mesh in &self.meshes {
            whole.join(mesh, at(Vec3::X * APART * bays, Vec3::ONE), Vec3::ONE);
        }
        whole.sliced(0.5)
    }

    /// Ready to be drawn: its large faces cut small, and every corner knows how open it lies
    /// among this and `others`. `fine`: metres its large faces are cut to.
    fn settled(mut self, fine: f32, others: &[Mesh]) -> Self {
        for (make, mesh) in Make::ALL.into_iter().zip(&mut self.meshes) {
            if make.large() {
                *mesh = std::mem::take(mesh).sliced(fine);
            }
            if make == Make::Board {
                *mesh = std::mem::take(mesh).refined(table::fine);
            }
        }
        for make in Make::ALL.into_iter().filter(|make| make.behind()) {
            // They throw no shadow, so what nobody sees is not there.
            let mesh = &mut self.meshes[make as usize];
            let there = |i: &u32| seen(&mesh.corners[*i as usize]);
            let faces = mesh.order.as_chunks::<3>().0.iter();
            mesh.order = faces
                .filter(|f| f.iter().any(there))
                .flatten()
                .copied()
                .collect();
        }
        settle(&mut self.meshes, others, seen);
        // The shade is lit from within.
        for corner in &mut self.meshes[Make::Shade as usize].corners {
            corner.open = 1.0;
        }
        self
    }

    /// Hands its meshes to `props`, once for each of `bays`.
    fn stand(self, bays: &[f32], props: &mut Props) {
        for (make, mesh) in Make::ALL.into_iter().zip(self.meshes) {
            if mesh.order.is_empty() {
                continue;
            }
            let there = |bay: &f32| make.thing(at(Vec3::X * APART * bay, Vec3::ONE));
            let things = bays.iter().map(there).collect();
            props.add(CARRIAGE, make.layer(), mesh, things);
        }
    }
}

pub fn props(props: &mut Props) {
    let bay = |detail| {
        let mut bay = Kit::new(detail);
        window::bay(&mut bay);
        room::bay(&mut bay);
        bay
    };
    let (mut here, other, mut ends) = (bay(Detail::Near), bay(Detail::Far), Kit::new(Detail::Far));
    table::here(&mut here);
    room::here(&mut here);
    window::here(&mut here);
    room::ends(&mut ends);

    // Each lies in the light its neighbours leave it.
    let beside = |own: &Kit| {
        let bays = [-1.0, 1.0].map(|i| other.whole(i));
        [&bays[..], &[own.whole(0.0), ends.whole(0.0)]].concat()
    };
    let (near, far) = (beside(&here), beside(&other));
    let bays = OTHERS.into_iter().chain([0.0]).map(|i| other.whole(i));
    let all: Vec<Mesh> = bays.chain([ends.whole(0.0)]).collect();
    here.settled(FINE, &near).stand(&[0.0], props);
    other.settled(FAR, &far).stand(&OTHERS, props);
    ends.settled(FAR, &all).stand(&[0.0], props);

    window::panes(props);
    window::cover(props);
}

/// The lamps aboard; `glory` is a drop's light, `glow` what falls in from the world outside,
/// `spill` how much of their light reaches out.
pub fn lamps(sound: &Sound, glory: f32, glow: Vec3, spill: f32, lamps: &mut Vec<Lamp>) {
    // The table's lamp only hints at the song: lower in a calm part, up at a drop.
    let mood = 1.0 - 0.12 * sound.calm + 0.15 * glory;
    let warm = kelvin(2300.0);
    let bulb = LAMP + vec3(0.0, 0.2, 0.0);
    // Wide, so that cup and books throw long shadows over the table.
    lamps.push(Lamp::spot(
        bulb,
        3.2,
        warm * ((1.1 + 0.3 * sound.low) * mood),
        vec3(-0.35, -1.0, 0.0),
        1.45,
    ));
    lamps.push(Lamp::bulb(
        bulb + vec3(0.0, 0.05, 0.28),
        1.7,
        warm * (0.09 + 0.07 * sound.low),
    ));
    lamps.push(Lamp::bulb(vec3(-0.5, 1.2, 0.3), 6.5, warm * 3.6));
    // What the window lets in, in the world's colour: on its reveal from outside, and from
    // just inside on the curtains, the brass and the table.
    lamps.push(Lamp::bulb(vec3(-0.2, 0.2, WALL - 0.5), 4.0, glow * 2.5));
    lamps.push(Lamp::bulb(vec3(-0.9, 0.5, WALL + 0.5), 3.2, glow * 2.0));
    // The carriage's own light falls out of the windows onto what passes by.
    let out = vec3(0.0, -0.42, -1.0);
    let flood = Lamp::spot(
        vec3(0.0, 1.0, -2.0),
        26.0,
        warm * (spill * (10.0 + 2.0 * sound.level)),
        out,
        1.05,
    );
    lamps.push(Lamp {
        shadow: false,
        ..flood
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing on the table floats: the board is dark where a thing stands on it.
    #[test]
    fn what_stands_on_the_table_darkens_it() {
        let mut here = Kit::new(Detail::Near);
        table::here(&mut here);
        let own = [here.whole(0.0)];
        let here = here.settled(FINE, &own);
        let board = &here.meshes[Make::Board as usize];
        let open = |at: Vec3| {
            let top = board.corners.iter().filter(|c| c.normal.y > 0.9);
            let near = top.min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
            near.expect("a table").open
        };
        let away = open(vec3(0.3, table::TOP, -1.3));
        for foot in [LAMP, table::CUP, table::BOOKS] {
            let under = open(foot);
            assert!(
                under < 0.2 && away > 0.9,
                "{under} under {foot}, {away} away"
            );
        }
        // Beside the saucer's rim it is still darker than in the open.
        let rim = open(table::CUP + Vec3::X * 0.092);
        assert!(rim < 0.9 * away, "{rim} at the saucer's rim");
    }
}
