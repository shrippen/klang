//! Of what the eyes see of a land: in which order its ground is drawn, and what is left out
//! to measure what it costs.

use glam::Vec2;

use super::roam::away;
use crate::land::NODE;

/// A part of the land left out, to measure what it costs (`Stage::omit`).
#[derive(Clone, Copy, Debug)]
pub enum Omit {
    Ground,
    /// The kind of plant of this number (`Scene::land`).
    Kind(usize),
    /// Trees farther off than this many metres.
    Beyond(f32),
}

/// Orders the ground's nodes, (first corner x, z, level, 0) with quads of `cell` metres at
/// level 0, from `head` on: what a ridge hides is then never shaded.
pub fn near_first(nodes: &mut [[f32; 4]], head: Vec2, cell: f32) {
    let far = |node: &[f32; 4]| {
        let low = Vec2::new(node[0], node[1]);
        away(head, low, low + cell * NODE as f32 * node[2].exp2())
    };
    nodes.sort_by(|a, b| far(a).total_cmp(&far(b)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_is_drawn_near_first() {
        // Nodes of 16 and 32 metres, listed back to front; the large one begins nearest.
        let mut nodes = [
            [320.0, 0.0, 0.0, 0.0],
            [160.0, 0.0, 0.0, 0.0],
            [-8.0, -8.0, 1.0, 0.0],
        ];
        near_first(&mut nodes, Vec2::ZERO, 1.0);
        assert_eq!(nodes.map(|n| n[0]), [-8.0, 160.0, 320.0]);
    }
}
