//! The stage: a scene, drawn as it sounds, from one place or two.

use glam::{Mat4, Vec2, Vec3};

use crate::gpu::Gpu;
use crate::light::{Lamp, smoothstep};
use crate::meter::{Probe, Rec, Spent};
use crate::pass::after::{After, Trail};
use crate::pass::cross::{Cross, Left};
use crate::pass::shade::{self, Shade};
use crate::pass::solid::{Lit, Solid, fresh_depth};
use crate::pass::store::{LAMPS, Moment, SPOTS, Store};
use crate::pass::{DEPTH, LIGHT, colour, sheet, whole};
use crate::picture::{Picture, Refused};
use crate::props::Props;
use crate::quality::Quality;
use crate::scene::{Scene, Setting};
use crate::sound::Sound;
use crate::timer::Timer;
use crate::view::View;

mod change;

pub use change::{Change, Loaded, Loader, Way};

/// What becomes of a scene's light.
#[derive(Clone, Copy)]
enum End<'a> {
    /// Developed into the shot's target.
    Develop,
    /// Kept as an old picture, one an eye.
    Keep(&'a Cross, &'a [Left]),
    /// Mixed with the old picture, then developed into the target.
    Cross(&'a Cross, &'a [Left]),
}

/// What a finished picture is made of. The values are ready for a screen (sRGB), so a
/// sampler must not convert them again.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Textures as large as one eye's picture.
struct Eye {
    size: [u32; 2],
    /// Several samples a pixel, or the light itself with one.
    lit: wgpu::TextureView,
    light: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    trail: Trail,
}

pub struct Stage {
    store: Store,
    solid: Solid,
    shade: Shade,
    after: After,
    timer: Option<Timer>,
    probe: Probe,
    eyes: Vec<Eye>,
    quality: Quality,
    cost: Option<f32>,
    changing: Option<change::Changing>,
}

/// One picture to draw: from where, into what, how many pixels.
pub struct Shot<'a> {
    pub view: View,
    pub target: &'a wgpu::TextureView,
    pub size: [u32; 2],
}

/// How the scene stands, moves and sounds in this frame.
pub struct Now<'a> {
    /// The scene's things (`Scene::props`), of the scene the stage was built for.
    pub props: &'a Props,
    pub setting: &'a Setting,
    pub sound: &'a Sound,
    /// Seconds since the start.
    pub time: f32,
}

/// Metres from the eye within which a lamp lights what fills most of the picture: it goes
/// before all others, less so towards the second value.
const AT_HAND: [f32; 2] = [3.0, 4.0];
/// How far above the first lamp left out (as a share of it) a lamp comes to full light.
const FADE: f32 = 0.3;

/// The lamps worth drawing: the brightest where the eye is; those with a shadow first. The
/// weakest of them are dimmed, so none pops as it enters or leaves the choice.
fn chosen(lamps: &[Lamp], at: Vec3, quality: &Quality) -> (Vec<Lamp>, usize) {
    let weight = |l: &Lamp| {
        let far = l.at.distance(at);
        let at_hand = 1.0 - smoothstep(AT_HAND[0], AT_HAND[1], far);
        l.colour.max_element() * l.reach / (4.0 + far) * (1.0 + 1000.0 * at_hand)
    };
    let mut all: Vec<Lamp> = lamps
        .iter()
        .filter(|l| l.colour.max_element() > 1e-3)
        .copied()
        .collect();
    all.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    let most = quality.lamps.min(LAMPS);
    let cut = all.get(most).map_or(0.0, weight);
    all.truncate(most);
    if cut > 0.0 {
        for lamp in &mut all {
            lamp.colour *= smoothstep(1.0, 1.0 + FADE, weight(lamp) / cut);
        }
    }

    all.sort_by_key(|l| !l.shadow);
    let shadows = all.iter().filter(|l| l.shadow).count();
    (all, shadows.min(quality.spots).min(SPOTS))
}

impl Stage {
    /// Fails when the scene's shader does.
    pub fn new(gpu: &Gpu, scene: &dyn Scene, quality: Quality) -> Result<Self, String> {
        let device = &gpu.device;
        let store = Store::new(device);
        Ok(Self {
            solid: Solid::new(device, &store.layout, scene, quality.samples)?,
            shade: Shade::new(device, quality.shade),
            after: After::new(device, &store, FORMAT)?,
            timer: Timer::new(device, &gpu.queue),
            probe: Probe::default(),
            store,
            eyes: Vec::new(),
            quality,
            cost: None,
            changing: None,
        })
    }

    /// Draws finer or plainer from the next frame on.
    pub fn refine(&mut self, gpu: &Gpu, quality: Quality) {
        if quality == self.quality {
            return;
        }
        self.quality = quality;
        self.solid.refine(&gpu.device, quality.samples);
        self.eyes.clear();
        self.refine_change(&gpu.device);
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    /// Gives back the picture and shadow buffers; the next `draw` makes them anew. Pipelines,
    /// things and pictures stay.
    pub fn release(&mut self, gpu: &Gpu) {
        self.eyes.clear();
        self.shade = Shade::new(&gpu.device, 1);
    }

    /// Takes a picture under `id`, which the scene names to its shader. It replaces what was
    /// there and goes to the card with the next frames, a few at a time.
    pub fn picture(&mut self, id: u32, picture: Picture) -> Result<(), Refused> {
        self.store.album.add(id, picture, self.quality.close)
    }

    /// Lets go of a picture; its room is free for another.
    pub fn forget(&mut self, id: u32) {
        self.store.album.forget(id);
    }

    /// Close pictures (`Setting::close`) as of the last frame that the app is to hand in,
    /// again if it did before: they are not there, or not fine.
    pub fn wanted(&self) -> Vec<u32> {
        self.store.album.wanted()
    }

    /// Pictures still on their way to the card: draw on until there are none.
    pub fn queued(&self) -> usize {
        self.store.album.queued()
    }

    /// What the pictures take of the card's memory.
    pub fn picture_bytes(&self) -> u64 {
        self.store.album.bytes()
    }

    /// Milliseconds the card took for a frame of late, once: for the governor.
    pub fn cost(&mut self) -> Option<f32> {
        self.cost.take()
    }

    /// Times every pass and counts shader runs from now on, for `spent`.
    pub fn meter(&mut self, gpu: &Gpu) {
        self.probe.meter(&gpu.device, &gpu.queue);
    }

    /// What the last frame drawn was made of and, once metered, what it took. The frame must
    /// have been submitted; waits until the card is done with it.
    pub fn spent(&mut self, gpu: &Gpu) -> Spent {
        self.probe.spent(&gpu.device)
    }

    /// The pixels drawn for a picture of `size`.
    fn sized(&self, size: [u32; 2]) -> [u32; 2] {
        size.map(|n| ((n as f32 * self.quality.scale) as u32).max(8))
    }

    fn fit(&mut self, device: &wgpu::Device, at: usize, size: [u32; 2]) {
        let quality = &self.quality;
        let size = self.sized(size);
        if self.eyes.get(at).is_some_and(|eye| eye.size == size) {
            return;
        }
        let light = whole(&sheet(device, size, LIGHT, 1, 1));
        let trail = self.after.trail(device, &light, size, quality.air > 0);
        let many = quality.samples > 1;
        let eye = Eye {
            size,
            lit: if many {
                whole(&sheet(device, size, LIGHT, quality.samples, 1))
            } else {
                light.clone()
            },
            light: many.then_some(light),
            depth: whole(&sheet(device, size, DEPTH, quality.samples, 1)),
            trail,
        };
        self.eyes.truncate(at);
        self.eyes.push(eye);
    }

    /// Draws the shots (one, or one per eye) into `orders`; the caller submits them, then
    /// calls `sent`.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        orders: &mut wgpu::CommandEncoder,
        shots: &[Shot],
        now: &Now,
    ) {
        self.turn(gpu, orders, shots, now, None);
    }

    /// Writes the frame's numbers for the eyes, fitted before. Returns how many lamps were
    /// chosen (`from` the first eye) and the maps to draw.
    fn tell(
        &self,
        queue: &wgpu::Queue,
        shots: &[Shot],
        from: Vec3,
        now: &Now,
    ) -> (usize, Mat4, Vec<Mat4>) {
        let setting = now.setting;
        let (lamps, shadows) = chosen(&setting.lamps, from, &self.quality);
        let spotmaps: Vec<_> = lamps[..shadows].iter().map(shade::spotmap).collect();
        let moment = Moment {
            setting,
            sound: now.sound,
            quality: &self.quality,
            time: now.time,
            sunmap: shade::sunmap(&setting.sun, self.shade.side()),
            lamps: &lamps,
            spotmaps: &spotmaps,
        };
        self.store.shared(queue, &moment);
        for (i, shot) in shots.iter().enumerate() {
            let size = self.eyes[i].size.map(|n| n as f32);
            self.store
                .eye(queue, i, &shot.view, Vec2::from(size), &moment);
        }
        (lamps.len(), moment.sunmap, spotmaps)
    }

    /// One scene's frame, ending as `end` says.
    fn lay(
        &mut self,
        gpu: &Gpu,
        orders: &mut wgpu::CommandEncoder,
        shots: &[Shot],
        now: &Now,
        end: End,
    ) {
        let Some(first) = shots.first() else { return };
        for (i, shot) in shots.iter().enumerate() {
            self.fit(&gpu.device, i, shot.size);
        }
        if self.shade.side() != self.quality.shade {
            self.shade = Shade::new(&gpu.device, self.quality.shade);
        }

        let setting = now.setting;
        // An old scene's frame: the card's queue of pictures, the clock and the counts are
        // the new scene's.
        let own = !matches!(end, End::Keep(..));
        if own {
            self.store
                .pictures(&gpu.device, &gpu.queue, self.quality.close, &setting.close);
        }
        let (lamps, sunmap, spotmaps) = self.tell(&gpu.queue, shots, first.view.at, now);

        if let Some(timer) = self.timer.as_ref().filter(|_| own) {
            timer.begin(orders);
        }
        let shines = setting.sun.colour.max_element() > 1e-3;
        // Before the maps: a new thing throws its shadow in the same picture.
        self.solid
            .follow(&gpu.device, &gpu.queue, orders, now.props);
        let maps =
            std::iter::once(shines.then_some(sunmap)).chain(spotmaps.iter().copied().map(Some));
        // Out of `self` while the passes borrow it.
        let mut probe = if own {
            std::mem::take(&mut self.probe)
        } else {
            Probe::default()
        };
        probe.start(lamps);
        let rec = &mut Rec {
            orders,
            probe: &mut probe,
        };
        let frame = &self.store.groups[0];
        self.solid
            .stir(&gpu.queue, rec, frame, now.time, &self.quality);
        self.shade.draw(
            &gpu.queue,
            rec,
            &self.store,
            &self.solid,
            setting.hidden,
            maps,
        );
        let sizes: Vec<_> = self.eyes[..shots.len()].iter().map(|e| e.size).collect();
        let groups = [frame, &self.shade.group];
        self.solid
            .bake(&gpu.device, &gpu.queue, rec, groups, &sizes, &self.quality);

        let sparks = (setting.sparks as f32 * self.quality.sparks) as u32;
        for (i, shot) in shots.iter().enumerate() {
            self.look(&gpu.device, rec, i, setting.hidden, sparks);
            self.finish(&gpu.device, rec, i, shot.target, end);
        }
        if !own {
            return;
        }
        probe.resolve(orders);
        self.probe = probe;
        if let Some(timer) = &mut self.timer {
            timer.end(orders);
        }
    }

    fn finish(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        at: usize,
        target: &wgpu::TextureView,
        end: End,
    ) {
        let (trail, frame) = (&self.eyes[at].trail, &self.store.groups[at]);
        let groups = Cross::groups(&self.store, &self.shade, at);
        match end {
            End::Develop => self.after.develop(rec, frame, &self.shade, trail, target),
            End::Keep(cross, left) => cross.keep(device, rec, groups, trail, None, &left[at]),
            End::Cross(cross, left) => {
                // One eye may have come since the old picture was made.
                let old = left.get(at).or(left.last());
                cross.develop(device, rec, groups, trail, old, target);
            }
        }
    }

    fn look(&self, device: &wgpu::Device, rec: &mut Rec, at: usize, hidden: u32, sparks: u32) {
        let (eye, frame) = (&self.eyes[at], &self.store.groups[at]);
        let fresh = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let what = wgpu::RenderPassDescriptor {
            color_attachments: &[Some(colour(&eye.lit, eye.light.as_ref(), fresh))],
            depth_stencil_attachment: Some(fresh_depth(&eye.depth)),
            ..Default::default()
        };
        rec.pass("scene", what, |pass, tally| {
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, &self.shade.group, &[]);
            self.solid.draw(pass, tally, hidden, sparks);
        });
        let drawn = eye.light.as_ref().unwrap_or(&eye.lit);
        let lit = Lit {
            eye: at,
            frame,
            depth: &eye.depth,
            to: drawn,
        };
        self.solid.light(device, rec, lit);

        let air = self.quality.air > 0;
        self.after.light(rec, frame, &self.shade, &eye.trail, air);
    }

    /// The orders are on their way: notes what an earlier frame cost.
    pub fn sent(&mut self, gpu: &Gpu) {
        self.solid.sent();
        if let Some(ms) = self.timer.as_mut().and_then(|t| t.read(&gpu.device)) {
            // A change costs more than either scene: nothing to govern by.
            self.cost = self.changing.is_none().then_some(ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;

    #[test]
    fn near_bright_lamps_win_and_spots_come_first() {
        let bulb = |x: f32, power: f32| Lamp::bulb(Vec3::X * x, 20.0, Vec3::splat(power));
        let spot = Lamp::spot(Vec3::X * 3.0, 20.0, Vec3::ONE, Vec3::NEG_Y, 0.5);
        let mut quality = Quality::HIGH;
        quality.lamps = 3;
        let all = [
            bulb(500.0, 1.0),
            bulb(1.0, 2.0),
            bulb(1.0, 0.0),
            spot,
            bulb(2.0, 1.0),
        ];
        let (lamps, shadows) = chosen(&all, Vec3::ZERO, &quality);
        assert_eq!((lamps.len(), shadows), (3, 1));
        assert!(lamps[0].shadow && lamps.iter().all(|l| l.at.x < 10.0));
    }

    #[test]
    fn a_lamp_leaving_the_choice_fades() {
        let mut quality = Quality::HIGH;
        quality.lamps = 4;
        // A row of lamps of unlike strength, ridden past at 12 m/s.
        let power = |i: usize| 1.0 + (i % 3) as f32;
        let brightness = |frame: usize| {
            let at = |i: usize| vec3(i as f32 * 5.0 - frame as f32 * 0.2, 0.0, -8.0);
            let all: Vec<_> = (0..24)
                .map(|i| Lamp::bulb(at(i), 20.0, Vec3::splat(power(i))))
                .collect();
            let (lamps, _) = chosen(&all, Vec3::ZERO, &quality);
            let shown = |i: usize| lamps.iter().find(|l| l.at == at(i));
            (0..24)
                .map(|i| shown(i).map_or(0.0, |l| l.colour.x / power(i)))
                .collect::<Vec<f32>>()
        };
        let mut before = brightness(0);
        for frame in 1..600 {
            let now = brightness(frame);
            for (i, (a, b)) in before.iter().zip(&now).enumerate() {
                assert!(
                    (a - b).abs() < 0.2,
                    "lamp {i} jumps from {a} to {b} in frame {frame}"
                );
            }
            before = now;
        }
    }
}
