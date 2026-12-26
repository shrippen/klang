//! The bones of a model and its clips: from a pose to one matrix a bone. CPU only.

use glam::{Affine3A, Quat, Vec3, Vec4};

use super::pose::Pose;

#[derive(Clone, Copy)]
pub struct Trs {
    pub at: Vec3,
    pub turn: Quat,
    pub size: Vec3,
}

/// One node of the file's tree.
#[derive(Clone, Copy)]
pub struct Joint {
    /// Where its parent stands in `Rig::joints`: always before it.
    pub parent: Option<usize>,
    pub rest: Trs,
    /// A node written as a matrix: it does not move.
    pub fixed: Option<Affine3A>,
}

/// What a vertex hangs on: a node, and the way from the vertex's space into the node's.
#[derive(Clone, Copy)]
pub struct Bone {
    pub joint: usize,
    pub bind: Affine3A,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Moves {
    Place,
    Turn,
    Size,
}

/// How a value goes from one key to the next.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Between {
    Line,
    Step,
}

/// The keys of one value of one node.
pub struct Track {
    pub joint: usize,
    pub moves: Moves,
    pub between: Between,
    /// Ascending, one for each value.
    pub times: Vec<f32>,
    pub values: Vec<Vec4>,
}

pub struct Clip {
    pub name: String,
    pub long: f32,
    pub tracks: Vec<Track>,
}

#[derive(Default)]
pub struct Rig {
    /// Parents before their children.
    pub joints: Vec<Joint>,
    pub bones: Vec<Bone>,
    pub clips: Vec<Clip>,
}

/// Room to work in, kept from figure to figure.
#[derive(Default)]
pub struct Scratch {
    now: Vec<Trs>,
    next: Vec<Trs>,
    world: Vec<Affine3A>,
}

impl Trs {
    fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.size, self.turn, self.at)
    }

    fn mix(&self, to: &Self, share: f32) -> Self {
        Self {
            at: self.at.lerp(to.at, share),
            turn: mix(self.turn, to.turn, share),
            size: self.size.lerp(to.size, share),
        }
    }
}

/// The short way between two turns.
fn mix(from: Quat, to: Quat, share: f32) -> Quat {
    let to = if from.dot(to) < 0.0 { -to } else { to };
    let between = from * (1.0 - share) + to * share;
    Quat::from_vec4(Vec4::from(between).normalize_or(Vec4::W))
}

/// The rows of a bone's matrix, as the card takes them.
pub fn rows(m: Affine3A) -> [Vec4; 3] {
    let turn = m.matrix3.transpose();
    let at = m.translation;
    [
        Vec3::from(turn.x_axis).extend(at.x),
        Vec3::from(turn.y_axis).extend(at.y),
        Vec3::from(turn.z_axis).extend(at.z),
    ]
}

impl Track {
    fn apply(&self, time: f32, to: &mut Trs) {
        let after = self.times.partition_point(|&t| t <= time);
        let (a, b) = (after.saturating_sub(1), after.min(self.times.len() - 1));
        let (from, till) = (self.times[a], self.times[b]);
        let share = match self.between {
            Between::Line if till > from => ((time - from) / (till - from)).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let (a, b) = (self.values[a], self.values[b]);
        match self.moves {
            Moves::Place => to.at = a.lerp(b, share).truncate(),
            Moves::Size => to.size = a.lerp(b, share).truncate(),
            Moves::Turn => {
                let unit = |v: Vec4| Quat::from_vec4(v.normalize_or(Vec4::W));
                to.turn = mix(unit(a), unit(b), share);
            }
        }
    }
}

impl Rig {
    /// The nodes as `clip` has them at `time` (it loops).
    fn sample(&self, clip: Option<usize>, time: f32, out: &mut Vec<Trs>) {
        out.clear();
        out.extend(self.joints.iter().map(|j| j.rest));
        let Some(clip) = clip.and_then(|at| self.clips.get(at)) else {
            return;
        };
        let time = if clip.long > 0.0 && time.is_finite() {
            time.rem_euclid(clip.long)
        } else {
            0.0
        };
        for track in &clip.tracks {
            track.apply(time, &mut out[track.joint]);
        }
    }

    /// Each bone's matrix in `pose`, from the vertex's space into the model's.
    pub fn pose<'a>(
        &'a self,
        pose: &Pose,
        room: &'a mut Scratch,
    ) -> impl Iterator<Item = Affine3A> + 'a {
        self.sample(None, 0.0, &mut room.now);
        for (i, (clip, time, share)) in pose.layers().enumerate() {
            self.sample(clip, time, &mut room.next);
            let share = if i == 0 { 1.0 } else { share };
            for (now, next) in room.now.iter_mut().zip(&room.next) {
                *now = now.mix(next, share);
            }
        }

        room.world.clear();
        for (joint, local) in self.joints.iter().zip(&room.now) {
            let local = joint.fixed.unwrap_or_else(|| local.matrix());
            let parent = joint.parent.map_or(Affine3A::IDENTITY, |p| room.world[p]);
            room.world.push(parent * local);
        }
        let world = &room.world;
        self.bones.iter().map(move |b| world[b.joint] * b.bind)
    }
}
