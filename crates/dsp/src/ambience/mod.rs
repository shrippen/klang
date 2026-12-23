//! The quiet sound environment of each mode, synthesized: a seamless stereo loop.
//!
//! ```text
//!  recipe ─▶ layers ─┬─ dry ─────────────────┐
//!  (table)  noise    └─ send ─▶ reverb ──────┴─▶ band limit ─▶ level, soft ceiling ─▶ Loop
//!           drone
//!           events
//! ```
//!
//! Everything is written into a ring as long as the loop, so the last frame leads into the
//! first: noise is crossfaded onto its own start, drones and swells run whole cycles, events
//! and reverb tails wrap round.

mod events;
mod master;
mod recipes;
mod synth;
#[cfg(test)]
mod tests;

pub use recipes::NAMES;

/// Sample rate of every loop.
const RATE: u32 = 32_000;
/// Length of every loop.
const SECONDS: u32 = 28;
const FRAMES: usize = (RATE * SECONDS) as usize;

type Ring = Vec<[f32; 2]>;

/// A stereo loop: the last frame leads into the first.
#[derive(Clone, PartialEq)]
pub struct Loop {
    pub rate: u32,
    pub frames: Vec<[f32; 2]>,
}

/// The ambience of the mode `mode`, `None` for an unknown one.
pub fn render(mode: &str) -> Option<Loop> {
    let scene = recipes::scene(mode)?;
    let mut dry = vec![[0.0; 2]; FRAMES];
    let mut send = vec![[0.0; 2]; FRAMES];
    for (i, layer) in scene.layers.iter().enumerate() {
        let mut rng = synth::Rng::new(mode, i);
        let out = layer.render(&mut rng);
        for (n, frame) in out.iter().enumerate() {
            for c in 0..2 {
                dry[n][c] += frame[c];
                send[n][c] += frame[c] * layer.send;
            }
        }
    }
    master::finish(&mut dry, &send, scene.rt60);
    Some(Loop {
        rate: RATE,
        frames: dry,
    })
}
