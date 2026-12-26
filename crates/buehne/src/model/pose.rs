//! Which movement a figure is in, how far, and the change from one to another.
//!
//! ```text
//!  layers, oldest first:   walk ──► walk + dance·w ──► dance      (w rises 0 → 1)
//! ```

use super::Model;
use crate::light::smoothstep;

/// Movements mixed at once: a change before the last is done keeps both, so nothing jumps.
const LAYERS: usize = 4;

/// One movement and how much it counts over those before it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Layer {
    /// None: the rest pose.
    clip: Option<usize>,
    /// Seconds into the clip.
    time: f32,
    weight: f32,
    /// What the weight rises by in a second.
    pace: f32,
}

/// Where a figure is in its movements. `Default` is its rest pose. Clips loop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    layers: [Layer; LAYERS],
    used: usize,
}

impl Pose {
    /// Clip `clip` (`Model::clip`), `seconds` from its start.
    pub fn at(clip: usize, seconds: f32) -> Self {
        let mut pose = Self::default();
        pose.push(Some(clip), seconds, 1.0, 0.0);
        pose
    }

    /// Turns softly to `clip`, from its start, over `over` seconds. Does nothing when that
    /// is where it goes already.
    pub fn change(&mut self, clip: usize, over: f32) {
        if self.current() == Some(clip) {
            return;
        }
        if over <= 0.0 {
            *self = Self::at(clip, 0.0);
            return;
        }
        if self.used == 0 {
            self.push(None, 0.0, 1.0, 0.0);
        }
        self.push(Some(clip), 0.0, 0.0, 1.0 / over);
    }

    /// The clip it is in or turning to.
    pub(super) fn current(&self) -> Option<usize> {
        self.layers[..self.used].last().and_then(|layer| layer.clip)
    }

    /// `seconds` pass for a figure of `model`. The clips run `tempo` times as fast (e.g.
    /// strides to the beat); a change takes its seconds whatever the tempo.
    pub fn step(&mut self, model: &Model, seconds: f32, tempo: f32) {
        for layer in &mut self.layers[..self.used] {
            layer.time += seconds * tempo;
            // Back to the clip's beginning: a time that grew on would lose its small steps.
            let long = layer.clip.map_or(0.0, |clip| model.length(clip));
            if long > 0.0 {
                layer.time = layer.time.rem_euclid(long);
            }
            layer.weight = (layer.weight + seconds.abs() * layer.pace).min(1.0);
        }
        // What lies under a full layer is not seen any more.
        let full = self.layers[..self.used]
            .iter()
            .rposition(|l| l.weight >= 1.0);
        if let Some(full) = full {
            self.layers.copy_within(full..self.used, 0);
            self.used -= full;
        }
    }

    /// Clip, time and share over the ones before, oldest first.
    pub(super) fn layers(&self) -> impl Iterator<Item = (Option<usize>, f32, f32)> + '_ {
        let soft = |w: f32| smoothstep(0.0, 1.0, w);
        self.layers[..self.used]
            .iter()
            .map(move |l| (l.clip, l.time, soft(l.weight)))
    }

    fn push(&mut self, clip: Option<usize>, time: f32, weight: f32, pace: f32) {
        if self.used == LAYERS {
            self.layers.copy_within(1.., 0);
            self.used -= 1;
        }
        self.layers[self.used] = Layer {
            clip,
            time,
            weight,
            pace,
        };
        self.used += 1;
    }
}
