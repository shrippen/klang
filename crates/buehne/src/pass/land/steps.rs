//! How far which mesh of a kind reaches at a quality, and which tiles are drawn with which.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use super::Tile;
use super::roam::{Sight, away};
use super::shape::Fine;
use crate::land::{Form, Plant};
use crate::light::Sun;

/// The numbers of a kind: one for each step of distance, and one without steps.
pub const SLOTS: u32 = 5;
pub const PLAIN_SLOT: u32 = 3;
/// As `PLAIN_SLOT`, unmoved by wind.
pub const STILL_SLOT: u32 = 4;
/// Below this share of leaves shadows are thrown by the plainest meshes.
const HALF: f32 = 0.5;
/// Where a mesh gives way to the next, from this share of the distance to that.
const BAND: [f32; 2] = [0.85, 1.15];
/// The share of its reach from which a kind fades away.
const ENDING: f32 = 0.82;
pub const ALWAYS: [f32; 2] = [-2.0, -1.0];
pub const NEVER: [f32; 2] = [1e9, 2e9];

/// `Brood` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Brood {
    colour: Vec3,
    tall: f32,
    stem: Vec3,
    number: u32,
    come: [f32; 2],
    go: [f32; 2],
    thin: [f32; 2],
    keep: f32,
    least: f32,
    sway: f32,
    shiver: f32,
    through: f32,
    gloss: f32,
}

/// How a form takes the wind and the light: sway, shiver, through, gloss.
fn nature(form: Form) -> [f32; 4] {
    match form {
        Form::Grass => [0.75, 0.04, 0.8, 0.3],
        Form::Flower => [0.55, 0.04, 0.6, 0.1],
        Form::Fern => [0.22, 0.05, 0.9, 0.4],
        Form::Leaves => [0.2, 0.04, 1.0, 0.4],
        Form::Bush => [0.12, 0.04, 0.5, 0.3],
        Form::Conifer => [0.07, 0.006, 0.2, 0.1],
        Form::Broadleaf => [0.09, 0.03, 0.8, 0.3],
    }
}

/// One mesh of a kind and the distances it is drawn over.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub fine: Fine,
    pub come: [f32; 2],
    pub go: [f32; 2],
}

/// How one kind is drawn at a quality.
pub struct Drawn {
    pub reach: f32,
    /// Share of its places taken near the eye, and of those left far off.
    pub keep: f32,
    pub least: f32,
    pub steps: Vec<Step>,
}

impl Drawn {
    pub fn new(plant: &Plant, leaves: f32) -> Self {
        let scale = 0.4 + 0.6 * leaves;
        let reach = plant.reach * scale;
        let (keep, least) = if plant.form.low() {
            (leaves, 0.3)
        } else if plant.form.tree() {
            ((leaves * 2.0).clamp(0.5, 1.0), 1.0)
        } else {
            (0.4 + 0.6 * leaves, 0.6)
        };
        let end = [reach * ENDING, reach];
        let near = if plant.form.low() {
            (16.0 * plant.tall).max(9.0) * scale
        } else {
            (3.0 * plant.tall).max(14.0) * scale
        };
        let turns: &[(Fine, f32)] = if plant.form.low() {
            &[(Fine::Near, near), (Fine::Far, f32::MAX)]
        } else {
            &[
                (Fine::Near, near),
                (Fine::Mid, near * 3.5),
                (Fine::Far, f32::MAX),
            ]
        };
        let mut steps = Vec::new();
        let mut come = ALWAYS;
        for &(fine, turn) in turns {
            let band = BAND.map(|share| turn * share);
            let last = band[1] >= end[0];
            let go = if last { end } else { band };
            steps.push(Step { fine, come, go });
            if last {
                break;
            }
            come = band;
        }
        Self {
            reach,
            keep,
            least,
            steps,
        }
    }

    /// The share of places taken at `far` metres: as `grown` in `plant.wgsl`.
    pub fn kept(&self, far: f32) -> f32 {
        let thin = crate::light::smoothstep(self.reach * 0.3, self.reach * 0.85, far);
        self.keep * (1.0 + (self.least - 1.0) * thin)
    }

    pub fn brood(&self, plant: &Plant, number: u32, (come, go): ([f32; 2], [f32; 2])) -> Brood {
        let [sway, shiver, through, gloss] = nature(plant.form);
        Brood {
            colour: plant.colour,
            tall: plant.tall,
            stem: plant.stem,
            number,
            come,
            go,
            thin: [self.reach * 0.3, self.reach * 0.85],
            keep: self.keep,
            least: self.least,
            sway,
            shiver,
            through,
            gloss,
        }
    }
}

impl Brood {
    /// Unmoved by wind.
    pub fn stilled(self) -> Self {
        Self {
            sway: 0.0,
            shiver: 0.0,
            ..self
        }
    }
}

/// What a frame is chosen by.
pub struct Choice<'a> {
    /// In the world, as tiles are; `origin` is taken off for `sight` and `sun`.
    pub head: Vec2,
    pub origin: Vec2,
    pub sight: Sight,
    pub sun: &'a Sun,
    /// What the sun's map sees, and the far one with its radius.
    pub near: Sight,
    pub far: Option<(Sight, f32)>,
    pub leaves: f32,
    pub drawn: Vec<Drawn>,
}

/// One tile drawn with one mesh.
pub struct Draw {
    pub kind: usize,
    pub fine: Fine,
    pub slot: u32,
    pub places: wgpu::Buffer,
    pub count: u32,
    pub far: f32,
}

/// What is drawn this frame: into the picture, mirrored pictures and shadow maps.
#[derive(Default)]
pub struct Lists {
    pub seen: Vec<Draw>,
    pub mirrored: Vec<Draw>,
    pub cast: Vec<Draw>,
    pub cast_far: Vec<Draw>,
}

impl Lists {
    /// Adds what of `tile`, over `square`, is to be drawn.
    pub fn add(
        &mut self,
        choice: &Choice,
        kind: usize,
        plant: &Plant,
        (low, high): (Vec2, Vec2),
        tile: &Tile,
    ) {
        let Some(places) = &tile.places else { return };
        let drawn = &choice.drawn[kind];
        let near = away(choice.head, low, high);
        let count = tile.ranks.partition_point(|&r| r < drawn.kept(near)) as u32;
        if count == 0 {
            return;
        }
        // Farthest corner; half a metre of room for what hangs over the edge.
        let far = (choice.head - low)
            .abs()
            .max((choice.head - high).abs())
            .length();
        let draw = |fine, slot| Draw {
            kind,
            fine,
            slot,
            places: places.clone(),
            count,
            far: near,
        };

        let room = plant.tall;
        let (near_low, near_high) = (low - choice.origin, high - choice.origin);
        let box_low = Vec3::new(near_low.x - room, tile.heights[0] - room, near_low.y - room);
        let top = tile.heights[1] + 1.4 * room;
        let box_high = Vec3::new(near_high.x + room, top, near_high.y + room);
        if choice.sight.sees(box_low, box_high) {
            for (slot, step) in drawn.steps.iter().enumerate() {
                if far >= step.come[0] && near < step.go[1] {
                    self.seen.push(draw(step.fine, slot as u32));
                }
            }
            if plant.form.tree() {
                let fine = drawn.steps.len() > 1 && near < drawn.steps[1].go[0];
                let fine = if fine { Fine::Mid } else { Fine::Far };
                self.mirrored.push(draw(fine, PLAIN_SLOT));
            }
        }

        self.thrown(choice, plant, (box_low, box_high), draw);
    }

    /// Adds what of a tile in the box from `low` to `high` throws shadows.
    fn thrown(
        &mut self,
        choice: &Choice,
        plant: &Plant,
        (low, high): (Vec3, Vec3),
        draw: impl Fn(Fine, u32) -> Draw,
    ) {
        // By what the maps see, not by distance: a low sun throws shadows into them from
        // far along its way.
        if plant.form.tree()
            && let Some((far, _)) = &choice.far
            && far.sees(low, high)
        {
            self.cast_far.push(draw(Fine::Far, STILL_SLOT));
        }
        if !plant.form.low() && choice.near.sees(low, high) {
            let fine = if choice.leaves >= HALF {
                Fine::Mid
            } else {
                Fine::Far
            };
            self.cast.push(draw(fine, PLAIN_SLOT));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plant(form: Form, tall: f32, reach: f32) -> Plant {
        Plant {
            form,
            apart: 1.0,
            tall,
            reach,
            colour: Vec3::ONE,
            stem: Vec3::ONE,
            grows: |_| 1.0,
        }
    }

    /// Where one mesh goes, the next comes: no gap and no double.
    #[test]
    fn the_steps_of_distance_follow_each_other() {
        for (form, tall, reach) in [
            (Form::Grass, 0.4, 70.0),
            (Form::Broadleaf, 9.0, 1500.0),
            (Form::Bush, 1.0, 20.0),
        ] {
            for leaves in [1.0, 0.15] {
                let drawn = Drawn::new(&plant(form, tall, reach), leaves);
                let steps = &drawn.steps;
                assert_eq!(steps[0].come, ALWAYS);
                assert!(steps.windows(2).all(|w| w[0].go == w[1].come), "{steps:?}");
                assert_eq!(steps[steps.len() - 1].go[1], drawn.reach);
                assert!(steps.iter().all(|s| s.go[0] < s.go[1]), "{steps:?}");
            }
        }
    }
}
