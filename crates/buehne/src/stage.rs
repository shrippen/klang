//! The stage: a scene, drawn as it sounds, from one place or two.

use glam::{Mat4, Vec2, Vec3};

use crate::choice::chosen;
use crate::gpu::Gpu;
use crate::meter::{Probe, Rec, Spent};
use crate::pass::after::{After, Trail};
use crate::pass::airlight::{self, Cut, Ground};
use crate::pass::cross::{Cross, Left};
pub use crate::pass::land::Omit;
use crate::pass::land::TURNS;
use crate::pass::mask::Mask;
use crate::pass::painter::{Canvas, Lit, Painter};
use crate::pass::shade::{self, Shade, Shades};
use crate::pass::store::{EYES, Moment, Store};
use crate::pass::{DEPTH, LIGHT, sheet, whole};
use crate::picture::{Picture, Refused};
use crate::props::Props;
use crate::quality::Quality;
use crate::scene::{Scene, Setting};
use crate::sound::Sound;
use crate::timer::Timer;
use crate::view::{Lens, View};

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
    /// Pixels drawn, and those of the picture they are developed into.
    size: [u32; 2],
    target: [u32; 2],
    /// Several samples a pixel, or the light itself with one.
    lit: wgpu::TextureView,
    light: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    trail: Trail,
}

pub struct Stage {
    store: Store,
    painter: Painter,
    shade: Shade,
    /// `Scene::far_shade`, and what the far map was last drawn with.
    far: f32,
    far_drawn: Option<Mat4>,
    /// Metres the lit air reaches (`Scene::air`).
    air: f32,
    after: After,
    timer: Option<Timer>,
    probe: Probe,
    eyes: Vec<Eye>,
    /// The eyes are of an older quality: the next frame makes them anew. Until then they hold
    /// what is seen (`Stage::change`).
    stale: bool,
    quality: Quality,
    cost: Option<f32>,
    changing: Option<change::Changing>,
    /// None but in a headset.
    mask: Option<Mask>,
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

impl Stage {
    /// Fails when the scene's shader does.
    pub fn new(gpu: &Gpu, scene: &dyn Scene, quality: Quality) -> Result<Self, String> {
        let device = &gpu.device;
        let store = Store::new(device, &gpu.queue, scene.grains());
        Ok(Self {
            painter: Painter::new(device, &store.layout, scene, quality.samples)?,
            shade: Shade::new(
                device,
                quality.shade,
                far_layer(scene.far_shade()),
                cut(scene.air(), &quality),
            ),
            air: scene.air(),
            far: scene.far_shade(),
            far_drawn: None,
            after: After::new(device, &store, FORMAT)?,
            timer: Timer::new(device, &gpu.queue),
            probe: Probe::default(),
            store,
            eyes: Vec::new(),
            stale: false,
            quality,
            cost: None,
            changing: None,
            mask: None,
        })
    }

    /// Takes the things of another scene of the kind the stage was built for: its shader and
    /// pipelines stay. For a scene whose things come from outside (the globe's places).
    /// Letters (`Picture::ink`) named the old things: they are forgotten, pictures stay.
    pub fn renew(&mut self, gpu: &Gpu, props: &Props) {
        self.changing = None;
        self.store.album.forget_letters();
        self.painter.renew(&gpu.device, props);
    }

    /// Draws finer or plainer from the next frame on.
    pub fn refine(&mut self, gpu: &Gpu, quality: Quality) {
        if quality == self.quality {
            return;
        }
        self.quality = quality;
        self.painter.refine(&gpu.device, quality.samples);
        self.stale = true;
        if let Some(mask) = &mut self.mask {
            mask.refine(&gpu.device, quality.samples);
        }
        self.refine_change(&gpu.device);
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    /// Gives back the picture and shadow buffers; the next `draw` makes them anew. Pipelines,
    /// things and pictures stay. A change on its way is over: nobody sees it.
    pub fn release(&mut self, gpu: &Gpu) {
        self.eyes.clear();
        self.painter.release();
        self.changing = None;
        self.shade = Shade::new(&gpu.device, 1, far_layer(self.far), None);
        self.far_drawn = None;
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

    /// Leaves parts of the land out from the next frame on, to measure what they cost
    /// (`examples/alps.rs … cost`).
    pub fn omit(&mut self, parts: &[Omit]) {
        self.painter.omit(parts);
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
        let target = size;
        let size = self.sized(target);
        if let Some(eye) = self.eyes.get_mut(at).filter(|eye| eye.size == size) {
            eye.target = target;
            return;
        }
        let light = whole(&sheet(device, size, LIGHT, 1, 1));
        let trail = self.after.trail(device, &light, size, quality.air > 0);
        let many = quality.samples > 1;
        let eye = Eye {
            size,
            target,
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
    /// chosen (as seen `from` there) and the maps to draw.
    fn tell(
        &self,
        queue: &wgpu::Queue,
        shots: &[Shot],
        from: Vec3,
        now: &Now,
    ) -> (usize, Shades, Vec<Mat4>) {
        let setting = now.setting;
        let (lamps, shades) = chosen(&setting.lamps, from, &self.quality);
        let spotmaps: Vec<_> = lamps[..shades.len()].iter().map(shade::spotmap).collect();
        let side = self.shade.side();
        let towards = if self.far > 0.0 {
            shade::TOWARDS_FAR
        } else {
            shade::TOWARDS
        };
        let far = (self.far > 0.0).then(|| shade::farmap(&setting.sun, self.far, side));
        let moment = Moment {
            setting,
            sound: now.sound,
            quality: &self.quality,
            time: now.time,
            sunmap: shade::sunmap(&setting.sun, side, towards),
            far: far.map(|map| (map, self.far)),
            lamps: &lamps,
            spotmaps: &spotmaps,
            shades: &shades,
        };
        self.store.shared(queue, &moment);
        for (i, shot) in shots.iter().enumerate() {
            let size = self.eyes[i].size.map(|n| n as f32);
            self.store
                .eye(queue, i, &shot.view, Vec2::from(size), &moment);
            self.painter
                .tell(queue, i, &shot.view, self.eyes[i].size, &moment);
        }
        let shades = Shades {
            near: moment.sunmap,
            far: far.map(|map| (map, self.far)),
        };
        (lamps.len(), shades, spotmaps)
    }

    /// Textures for the eyes and the shadows, as large as this frame wants them.
    fn fit_all(&mut self, device: &wgpu::Device, shots: &[Shot]) {
        if std::mem::take(&mut self.stale) {
            self.eyes.clear();
        }
        for (i, shot) in shots.iter().enumerate() {
            self.fit(device, i, shot.size);
        }
        let (side, air) = (self.quality.shade, cut(self.air, &self.quality));
        if !self.shade.fits(side, air) {
            self.shade = Shade::new(device, side, far_layer(self.far), air);
            self.far_drawn = None;
        }
    }

    /// Chooses what of the land this frame draws.
    fn roam(&mut self, gpu: &Gpu, shots: &[Shot], setting: &Setting, shades: &Shades) {
        let views: Vec<_> = shots.iter().map(|shot| shot.view).collect();
        let quality = &self.quality;
        self.painter.roam(
            &gpu.device,
            &gpu.queue,
            &views,
            (&setting.sun, shades),
            quality,
        );
    }

    /// Draws the far map once per window; again as long as land and plants are still coming.
    fn keep_far(&mut self, queue: &wgpu::Queue, rec: &mut Rec, shades: &Shades) {
        let Some((map, _)) = shades.far.filter(|far| self.far_drawn != Some(far.0)) else {
            return;
        };
        self.shade
            .draw_far(queue, rec, &self.store, &self.painter, map);
        self.far_drawn = self.painter.whole().then_some(map);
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
        if shots.is_empty() {
            return;
        }
        self.fit_all(&gpu.device, shots);

        let setting = now.setting;
        // An old scene's frame: the card's queue of pictures, the clock and the counts are
        // the new scene's.
        let own = !matches!(end, End::Keep(..));
        if own {
            self.store
                .pictures(&gpu.device, &gpu.queue, self.quality.close, &setting.close);
        }
        // Chosen from the middle of the head: no lamp differs from eye to eye.
        let from = shots.iter().map(|s| s.view.at).sum::<Vec3>() / shots.len() as f32;
        let (lamps, shades, spotmaps) = self.tell(&gpu.queue, shots, from, now);

        if let Some(timer) = self.timer.as_ref().filter(|_| own) {
            timer.begin(orders);
        }
        let shines = setting.sun.colour.max_element() > 1e-3;
        // Before the maps: a new thing throws its shadow in the same picture.
        self.painter
            .follow(&gpu.device, &gpu.queue, orders, now.props);
        self.roam(gpu, shots, setting, &shades);
        let maps = std::iter::once(shines.then_some(shades.near))
            .chain(spotmaps.iter().copied().map(Some));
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
        self.painter
            .stir(&gpu.queue, rec, frame, now.time, &self.quality);
        self.shade.draw(
            &gpu.queue,
            rec,
            &self.store,
            &self.painter,
            setting.hidden,
            maps,
        );
        if shines {
            self.keep_far(&gpu.queue, rec, &shades);
        }
        let sizes: Vec<_> = self.eyes[..shots.len()].iter().map(|e| e.size).collect();
        self.breathe(gpu, rec, shots, setting);
        let frame = &self.store.groups[0];
        let groups = [frame, &self.shade.group];
        self.painter
            .bake(&gpu.device, &gpu.queue, rec, groups, &sizes, &self.quality);

        let sparks = (setting.sparks as f32 * self.quality.sparks) as u32;
        for (i, shot) in shots.iter().enumerate() {
            let frame = &self.store.groups[i];
            self.painter
                .sift(&gpu.device, &gpu.queue, rec, frame, i, setting.hidden);
            self.look(&gpu.device, rec, i, setting.hidden, sparks);
            self.finish(&gpu.device, rec, i, shot.target, end);
        }
        if own {
            self.close(orders, probe);
        }
    }

    /// Fills the air with the light of sun and lamps, once for all eyes.
    fn breathe(&mut self, gpu: &Gpu, rec: &mut Rec, shots: &[Shot], setting: &Setting) {
        if self.air <= 0.0 {
            return;
        }
        // A headset's head turns on after this (`late`).
        let slack = if shots.len() > 1 { TURNS } else { 0.0 };
        let Some(view) = airlight::joined(shots.iter().map(|s| s.view), slack) else {
            return;
        };
        let ground = if self.painter.grounded() {
            Ground::Land
        } else {
            Ground::None
        };
        self.shade
            .air
            .tell(&gpu.queue, &view, self.air, &setting.air, ground);
        self.painter
            .breathe(&gpu.device, rec, &self.store.groups[0], &self.shade);
    }

    /// Ends the counting of a frame that was the scene's own.
    fn close(&mut self, orders: &mut wgpu::CommandEncoder, probe: Probe) {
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
        let canvas = Canvas {
            eye: at,
            groups: [frame, &self.shade.group],
            store: &self.store,
            lit: &eye.lit,
            light: eye.light.as_ref(),
            depth: &eye.depth,
            mask: self.mask.as_ref(),
        };
        self.painter.paint(device, rec, canvas, hidden, sparks);
        let drawn = eye.light.as_ref().unwrap_or(&eye.lit);
        let lit = Lit {
            eye: at,
            frame,
            maps: &self.shade.group,
            depth: &eye.depth,
            to: drawn,
        };
        self.painter.light(device, rec, lit);

        let corners = self.quality.air > 0;
        self.after
            .light(rec, frame, &self.shade, &eye.trail, corners);
    }

    /// Where the eyes are just before the frame is sent: a headset's head has moved on since
    /// `draw`. Call after `draw` (same views, newer poses), before submitting. Only
    /// the land is chosen by the view, with room for a turn; lamps and shadows hang on it too
    /// little to tell.
    pub fn late(&self, gpu: &Gpu, views: &[View]) {
        for (i, view) in views.iter().take(EYES).enumerate() {
            self.store.turn(&gpu.queue, i, view);
            self.painter.turn(&gpu.queue, i, view);
        }
    }

    /// The rim of eye `eye`'s picture that its lens never shows, from the next frame on:
    /// triangles in tangents, as `lens` (OpenXR's visibility mask). Nothing there is shaded;
    /// empty for none.
    pub fn hide(&mut self, gpu: &Gpu, eye: usize, lens: Lens, rim: &[Vec2]) {
        let samples = self.quality.samples;
        let mask = self
            .mask
            .get_or_insert_with(|| Mask::new(&gpu.device, samples));
        mask.set(&gpu.device, eye, lens, rim);
    }

    /// The orders are on their way: notes what an earlier frame cost.
    pub fn sent(&mut self, gpu: &Gpu) {
        self.painter.sent();
        if let Some(ms) = self.timer.as_mut().and_then(|t| t.read(&gpu.device)) {
            // A change costs more than either scene: nothing to govern by.
            self.cost = self.changing.is_none().then_some(ms);
        }
    }
}

/// How finely the lit air is cut, for a scene that has it to `air` metres.
fn cut(air: f32, quality: &Quality) -> Option<Cut> {
    (air > 0.0).then(|| Cut::of(quality, air))
}

/// The shadow maps need a layer more for far shadows.
fn far_layer(far: f32) -> shade::Far {
    if far > 0.0 {
        return shade::Far::With;
    }
    shade::Far::Without
}
