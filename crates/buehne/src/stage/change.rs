//! From one scene to the next without a hitch.
//!
//! ```text
//!  loader() ──► another thread: load(&B) ──► Loaded ──► change(how)
//!                                                          │
//!        draw_changing(B now, A now)  each frame:  A ─► left ─┐   (A lives on, or its
//!                                                  B ────────┴─► mixed ─► develop   last
//!                                                          │                      picture)
//!                                  `seconds` later: A and `left` are gone, B is drawn
//! ```
//!
//! The pictures (`Stage::picture`) stay: both scenes name them by their ids, the app forgets
//! those the old one alone had.

use glam::{Mat4, Vec3};

use super::{End, FORMAT, Now, Shot, Stage, cut, far_layer};
use crate::gpu::Gpu;
use crate::light::smoothstep;
use crate::meter::{Probe, Rec};
use crate::pass::cross::{Cross, Left, Shares};
use crate::pass::painter::Painter;
use crate::pass::shade::Shade;
use crate::pass::store::{Baked, EYES, layered};
use crate::quality::Leaving;
use crate::scene::Scene;

/// Seconds of a calm change.
const CALM_SECONDS: f32 = 1.2;

/// How the picture goes from the old scene to the new.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// The new one comes through the old, mixed as light.
    Fade,
    /// The old one goes into this colour, the new one comes out of it: black (`Vec3::ZERO`)
    /// or a light (linear, above 1 is white). It flashes: not with reduced motion.
    Through(Vec3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub way: Way,
    /// From the first frame to the last, by the new scene's time; 0 cuts. Where that time
    /// jumps back, the frame counts as none.
    pub seconds: f32,
}

impl Change {
    /// The one for reduced motion.
    pub const CALM: Self = Self {
        way: Way::Fade,
        seconds: CALM_SECONDS,
    };

    /// The shares of old and new when `done` of the way (0..1) lies behind.
    fn shares(&self, done: f32) -> Shares {
        match self.way {
            Way::Fade => {
                let new = smoothstep(0.0, 1.0, done);
                Shares {
                    old: 1.0 - new,
                    new,
                    through: Vec3::ZERO,
                }
            }
            Way::Through(through) => Shares {
                old: 1.0 - smoothstep(0.0, 0.5, done),
                new: smoothstep(0.5, 1.0, done),
                through,
            },
        }
    }
}

/// Makes scenes ready for one stage, on any thread: shaders, pipelines and meshes. Nothing
/// goes to the queue here; that is left to the thread that draws.
pub struct Loader {
    device: wgpu::Device,
    frame: wgpu::BindGroupLayout,
    samples: u32,
}

/// A scene ready to be changed to.
pub struct Loaded {
    painter: Painter,
    cross: Cross,
    /// `Scene::far_shade`, `air` and `grains`.
    far: f32,
    air: f32,
    grains: Baked,
}

/// What the stage draws one scene with, besides its own.
struct Rig {
    painter: Painter,
    shade: Shade,
    far: f32,
    far_drawn: Option<Mat4>,
    air: f32,
    grains: wgpu::TextureView,
}

impl Loader {
    /// Fails when the scene's shader does.
    pub fn load(&self, scene: &dyn Scene) -> Result<Loaded, String> {
        Ok(Loaded {
            painter: Painter::new(&self.device, &self.frame, scene, self.samples)?,
            cross: Cross::new(&self.device, &self.frame, FORMAT)?,
            far: scene.far_shade(),
            air: scene.air(),
            grains: Baked::new(scene.grains()),
        })
    }
}

/// A change on its way.
pub(super) struct Changing {
    how: Change,
    cross: Cross,
    /// The new scene's time at the last frame; None before the first.
    last: Option<f32>,
    /// Seconds of the way behind, summed frame by frame: a scene's clock may start over (the
    /// ride's does each hour). f64 holds the sum of the steps exactly.
    passed: f64,
    /// Of the last frame drawn.
    shares: Shares,
    /// The old picture, one an eye; empty while there is none.
    left: Vec<Left>,
    /// The old scene while it is still drawn.
    old: Option<Rig>,
}

impl Changing {
    /// How much of the way (0..1) lies behind at the new scene's `time`.
    fn go(&mut self, time: f32) -> f32 {
        let step = time - self.last.replace(time).unwrap_or(time);
        self.passed += f64::from(step.max(0.0));
        if self.how.seconds > 0.0 {
            (self.passed as f32 / self.how.seconds).min(1.0)
        } else {
            1.0
        }
    }
}

impl Stage {
    pub fn loader(&self, gpu: &Gpu) -> Loader {
        Loader {
            device: gpu.device.clone(),
            frame: self.store.layout.clone(),
            samples: self.quality.samples,
        }
    }

    /// Whether a change is on its way: the old scene is to be handed to `draw_changing`.
    pub fn changing(&self) -> bool {
        self.changing.is_some()
    }

    /// Begins the change to a scene that `loader` made ready. From the next frame on, `now`
    /// is the new scene's. Call between frames, the last one submitted.
    ///
    /// Within a change, what is seen right now stands as the old picture of the next.
    pub fn change(&mut self, gpu: &Gpu, loaded: Loaded, how: Change) {
        let Loaded {
            mut painter,
            cross,
            far,
            air,
            grains,
        } = loaded;
        // The quality may have changed while it was loading.
        painter.refine(&gpu.device, self.quality.samples);
        let shade = Shade::new(
            &gpu.device,
            self.quality.shade,
            far_layer(far),
            cut(air, &self.quality),
        );
        let mut rig = Rig {
            painter,
            shade,
            far,
            far_drawn: None,
            air,
            grains: layered(&gpu.device, &gpu.queue, &grains),
        };

        if let Some(changing) = &mut self.changing
            && changing.last.is_none()
        {
            // Nothing of the scene given before was seen: only the aim is another.
            changing.how = how;
            self.swap(&gpu.device, &mut rig);
            return;
        }
        let before = self.changing.take();
        let (shares, held) = before.map_or((Shares::NEW, None), |b| (b.shares, Some(b.left)));
        let held = held.unwrap_or_default();
        let left = self.stand(gpu, &cross, shares, held);
        self.swap(&gpu.device, &mut rig);
        // Mixed pictures stand. Without any picture the old scene is drawn for one.
        let lives = shares == Shares::NEW && self.quality.leaving == Leaving::Lives;
        self.changing = Some(Changing {
            how,
            cross,
            last: None,
            passed: 0.0,
            shares: Shares::OLD,
            old: (lives || left.is_empty()).then_some(rig),
            left,
        });
    }

    /// Draws with `rig` from now on; `rig` then holds what was drawn with before.
    fn swap(&mut self, device: &wgpu::Device, rig: &mut Rig) {
        std::mem::swap(&mut self.painter, &mut rig.painter);
        std::mem::swap(&mut self.shade, &mut rig.shade);
        std::mem::swap(&mut self.far, &mut rig.far);
        std::mem::swap(&mut self.far_drawn, &mut rig.far_drawn);
        std::mem::swap(&mut self.air, &mut rig.air);
        self.store.swap_grains(device, &mut rig.grains);
    }

    /// What the eyes show now, as light; `held` is the old picture they are mixed over, and
    /// what stays if there are no eyes.
    fn stand(&self, gpu: &Gpu, cross: &Cross, shares: Shares, held: Vec<Left>) -> Vec<Left> {
        if self.eyes.is_empty() {
            return held;
        }
        cross.share(&gpu.queue, shares);
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        let mut probe = Probe::default();
        let rec = &mut Rec {
            orders: &mut orders,
            probe: &mut probe,
        };
        let left = self.eyes.iter().enumerate().map(|(i, eye)| {
            let to = Left::new(&gpu.device, eye.target);
            let old = held.get(i).or(held.last());
            let groups = Cross::groups(&self.store, &self.shade, i);
            cross.keep(&gpu.device, rec, groups, &eye.trail, old, &to);
            to
        });
        let left = left.collect();
        gpu.queue.submit([orders.finish()]);
        left
    }

    /// A finer or plainer quality while changing.
    pub(super) fn refine_change(&mut self, device: &wgpu::Device) {
        let Some(changing) = &mut self.changing else {
            return;
        };
        if let Some(old) = &mut changing.old {
            old.painter.refine(device, self.quality.samples);
        }
        if self.quality.leaving == Leaving::Rests && !changing.left.is_empty() {
            changing.old = None;
        }
    }

    /// As `draw`, while the stage changes: `before` is the scene it is leaving, stepped on
    /// like the new one in `now`. Hand it in whenever `changing`; a plain quality looks at
    /// it once at most. Without a change it is not read.
    pub fn draw_changing(
        &mut self,
        gpu: &Gpu,
        orders: &mut wgpu::CommandEncoder,
        shots: &[Shot],
        now: &Now,
        before: &Now,
    ) {
        self.turn(gpu, orders, shots, now, Some(before));
    }

    /// One frame on the way; `draw` if the change is over or there is none.
    pub(super) fn turn(
        &mut self,
        gpu: &Gpu,
        orders: &mut wgpu::CommandEncoder,
        shots: &[Shot],
        now: &Now,
        before: Option<&Now>,
    ) {
        let shots = &shots[..shots.len().min(EYES)];
        let Some(mut changing) = self.changing.take() else {
            self.lay(gpu, orders, shots, now, End::Develop);
            return;
        };
        let done = changing.go(now.time);
        if let Some(before) = before {
            self.go_on(gpu, shots, before, &mut changing);
        }
        // Over, or nothing to come from.
        if done >= 1.0 || (changing.left.is_empty() && changing.old.is_none()) {
            self.lay(gpu, orders, shots, now, End::Develop);
            return;
        }
        changing.shares = changing.how.shares(done);
        changing.cross.share(&gpu.queue, changing.shares);
        let end = End::Cross(&changing.cross, &changing.left);
        self.lay(gpu, orders, shots, now, end);
        self.changing = Some(changing);
    }

    /// The old scene's frame, into the old picture. Its own orders, sent at once: the new
    /// scene writes the same numbers and shadow maps afterwards.
    fn go_on(&mut self, gpu: &Gpu, shots: &[Shot], before: &Now, changing: &mut Changing) {
        let Some(old) = &mut changing.old else { return };
        for (i, shot) in shots.iter().enumerate() {
            if changing.left.get(i).is_some_and(|l| l.size() == shot.size) {
                continue;
            }
            changing.left.truncate(i);
            changing.left.push(Left::new(&gpu.device, shot.size));
        }
        changing.cross.share(&gpu.queue, Shares::NEW);
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        self.swap(&gpu.device, old);
        let end = End::Keep(&changing.cross, &changing.left);
        self.lay(gpu, &mut orders, shots, before, end);
        gpu.queue.submit([orders.finish()]);
        self.painter.sent();
        self.swap(&gpu.device, old);

        if self.quality.leaving == Leaving::Rests {
            changing.old = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_begin_old_end_new_and_never_exceed_the_whole() {
        for way in [Way::Fade, Way::Through(Vec3::ONE)] {
            let how = Change { way, seconds: 1.0 };
            assert_eq!(how.shares(0.0).old, 1.0);
            assert_eq!(how.shares(1.0).new, 1.0);
            for step in 0..=100 {
                let s = how.shares(step as f32 / 100.0);
                assert!(s.old >= 0.0 && s.new >= 0.0 && s.old + s.new <= 1.0 + 1e-6);
            }
        }
    }
}
