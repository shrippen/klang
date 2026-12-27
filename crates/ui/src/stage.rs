//! The engine on Qt's Vulkan device, for the item in `stage.cpp`. Everything that touches
//! the card happens on Qt's render thread.
//!
//! ```text
//!  TrainRide (C++) ──► Journey (the item's: what is told, the ride)
//!                 └──► Core (this thread's: engine and picture, kept while the window lives)
//! ```

use std::cell::{Cell, RefCell};
use std::env;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use klang_buehne::glam::Vec2;
use klang_buehne::gpu::{self, Gpu, Handles};
use klang_buehne::picture::Picture;
use klang_buehne::quality::{Governor, Quality};
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::{COVER, Ride};
use klang_buehne::scene::Scene;
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::vk::{self, Handle};
use klang_buehne::wgpu;

use crate::journey::{Journey, Levels, Text};
use crate::pictures::Order;

/// Qt's renderer, chosen by the environment or here.
const BACKEND: &str = "QSG_RHI_BACKEND";
/// Extensions Qt adds to every Vulkan device it makes, `;` between them.
const QT_EXTENSIONS: &str = "QT_VULKAN_DEVICE_EXTENSIONS";
/// So many frames a texture outlives its last use: Qt has up to three on their way, and
/// wgpu does not know of them.
const OUTLIVES: u32 = 4;
/// Of a screen's frame the card may take this share.
const BUDGET: f32 = 0.6;
/// Drawn by the processor, a frame waits this many times its own length for the next.
const REST: f32 = 3.0;
/// An engine whose card was lost sooner than this after it was made is not made again.
const LIVES: Duration = Duration::from_secs(30);
/// Until the next look whether the engine is made.
const MAKING_MS: u32 = 50;
/// Seconds until the next look for a picture still being prepared.
const LOOK_AGAIN: f32 = 0.004;

/// How Qt is to draw.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Api {
    Default,
    Vulkan,
}

unsafe extern "C" {
    /// In `stage.cpp`: registers `TrainRide`, and puts Qt on Vulkan if asked (1).
    fn klang_stage_register(vulkan: i32);
}

/// Before anything that starts a thread: what Qt reads from the environment.
pub(crate) fn environment() {
    let extensions = gpu::EXTENSIONS.join(";");
    // SAFETY: called first in `main`, while the program has one thread.
    unsafe { env::set_var(QT_EXTENSIONS, extensions) };
}

/// Vulkan where a real card can it; with the environment's word, what that says.
fn api() -> Api {
    let vulkan = match env::var(BACKEND) {
        Ok(backend) => backend == "vulkan",
        Err(_) => gpu::real(),
    };
    if vulkan { Api::Vulkan } else { Api::Default }
}

/// To be called before the application starts.
pub(crate) fn register() {
    let api = api();
    if api == Api::Vulkan {
        log::info!("Qt draws with Vulkan");
    }
    // SAFETY: before Qt starts, on the main thread.
    unsafe { klang_stage_register(i32::from(api == Api::Vulkan)) };
}

struct Picked {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

struct Core {
    device: u64,
    made: Instant,
    gpu: Gpu,
    stage: Stage,
    governor: Governor,
    target: Option<Picked>,
    /// Textures of an old size, each with the frames it still has to live.
    old: Vec<(wgpu::Texture, u32)>,
}

/// The engine for one device of Qt's.
enum Made {
    Making(Making),
    Ready(Box<Core>),
    /// The engine cannot use this device.
    Never(u64),
}

/// The engine is being made on a thread of its own: Qt's window waits for this one.
struct Making {
    device: u64,
    thread: Option<JoinHandle<Result<Core, String>>>,
    /// The last one to go: wgpu then waits for the queue, which Qt's thread, this one, uses
    /// too. Else it would go on the other thread where making the engine fails.
    _queue: wgpu::Queue,
}

impl Drop for Making {
    /// Qt's device must outlive what is made on it.
    fn drop(&mut self) {
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

impl Made {
    /// # Safety
    /// The handles are those of Qt's scene graph on this thread.
    unsafe fn begin(from: &Device, refresh: f32) -> Self {
        let handles = Handles {
            instance: vk::Instance::from_raw(from.instance),
            api: from.api,
            card: vk::PhysicalDevice::from_raw(from.card),
            device: vk::Device::from_raw(from.device),
            family: from.family,
            queue: from.queue,
        };
        // SAFETY: Qt keeps the device until `sceneGraphInvalidated`, which drops this first.
        let gpu = unsafe { Gpu::adopt(&handles) };
        let device = from.device;
        match gpu {
            Ok(gpu) => Self::make(device, gpu, move |gpu| Core::new(device, gpu, refresh)),
            Err(why) => Self::never(device, &why),
        }
    }

    fn make(
        device: u64,
        gpu: Gpu,
        core: impl FnOnce(Gpu) -> Result<Core, String> + Send + 'static,
    ) -> Self {
        let queue = gpu.queue.clone();
        let thread = std::thread::Builder::new()
            .name("klang-stage".into())
            .spawn(move || core(gpu));
        match thread {
            Ok(thread) => Self::Making(Making {
                device,
                thread: Some(thread),
                _queue: queue,
            }),
            Err(why) => Self::never(device, &why.to_string()),
        }
    }

    fn never(device: u64, why: &str) -> Self {
        log::error!("no 3D ride: {why}");
        Self::Never(device)
    }

    /// The engine for `device`, made by `begin` where there is none yet, or where the card
    /// was lost to the one there was.
    fn of(slot: &mut Option<Self>, device: u64, begin: impl FnOnce() -> Self) -> &mut Self {
        let lost = match slot {
            Some(Self::Ready(core)) if core.device == device && core.gpu.lost() => {
                Some(core.made.elapsed())
            }
            _ => None,
        };
        if lost.is_some_and(|lived| lived < LIVES) {
            *slot = Some(Self::never(device, "the card is lost"));
        }
        if lost.is_some_and(|lived| lived >= LIVES)
            || slot.as_ref().map(Self::device) != Some(device)
        {
            // The old one goes first, with what it still has under way.
            *slot = None;
        }
        slot.get_or_insert_with(begin).look()
    }

    fn device(&self) -> u64 {
        match self {
            Self::Making(making) => making.device,
            Self::Ready(core) => core.device,
            Self::Never(device) => *device,
        }
    }

    /// Takes the engine over once it is made.
    fn look(&mut self) -> &mut Self {
        if let Self::Making(making) = self
            && let Some(thread) = making.thread.take_if(|thread| thread.is_finished())
        {
            let device = making.device;
            *self = match thread.join() {
                Ok(Ok(core)) => Self::Ready(Box::new(core)),
                Ok(Err(why)) => Self::never(device, &why),
                Err(_) => Self::never(device, "making it panicked"),
            };
        }
        self
    }
}

impl Drop for Core {
    /// The card must be done with our frames and Qt's before the textures go.
    fn drop(&mut self) {
        self.gpu.finish();
    }
}

thread_local! {
    /// Kept when the item goes, so that opening the mode again builds no pipelines.
    static CORE: RefCell<Option<Made>> = const { RefCell::new(None) };
}

/// The sound alone, as `stage.cpp` passes it on between two pictures.
#[repr(C)]
struct Sounded {
    spectrum: Utf8,
    level: f32,
    low: f32,
    mid: f32,
    high: f32,
}

/// Qt's device, as `stage.cpp` fills it in.
#[repr(C)]
struct Device {
    instance: u64,
    card: u64,
    device: u64,
    api: u32,
    family: u32,
    queue: u32,
}

#[repr(C)]
struct Utf8 {
    data: *const u8,
    len: usize,
}

impl Utf8 {
    /// # Safety
    /// `data` holds `len` bytes for as long as the result is used.
    unsafe fn text(&self) -> &str {
        if self.data.is_null() {
            return "";
        }
        let bytes = unsafe { std::slice::from_raw_parts(self.data, self.len) };
        std::str::from_utf8(bytes).unwrap_or_default()
    }
}

/// The item's properties, as `stage.cpp` passes them on.
#[repr(C)]
struct Told {
    stops: Utf8,
    line: Utf8,
    spectrum: Utf8,
    level: f32,
    low: f32,
    mid: f32,
    high: f32,
    lean_x: f32,
    lean_y: f32,
    beats: i32,
    running: bool,
    motion: bool,
}

/// What a draw left behind.
#[repr(C)]
#[derive(Default)]
struct Drawn {
    /// The Vulkan image with the picture; 0: none.
    image: u64,
    /// The number of the heard song's world; -1: none.
    world: i32,
    /// Another frame is wanted, after so many ms.
    wait_ms: u32,
    /// Pictures the item has drawn so far.
    frames: u32,
    moving: bool,
    failed: bool,
}

/// Milliseconds the card may take for a frame of a screen with `refresh` a second.
fn budget(refresh: f32) -> f32 {
    BUDGET * 1000.0 / refresh.max(1.0)
}

impl Core {
    /// Can take a second: the carriage's light is worked out, and the driver translates the
    /// shaders. Nothing is submitted to the card.
    fn new(device: u64, gpu: Gpu, refresh: f32) -> Result<Self, String> {
        let ride = Ride::default();
        ride.props();
        let governor = Governor::new(gpu.software, budget(refresh));
        let quality = if gpu.software {
            Quality::PLAIN
        } else {
            governor.quality()
        };
        let stage = Stage::new(&gpu, &ride, quality)?;
        Ok(Self {
            device,
            made: Instant::now(),
            gpu,
            stage,
            governor,
            target: None,
            old: Vec::new(),
        })
    }

    /// Nobody shows the ride: picture and shadow buffers go; pipelines and things stay.
    fn release(&mut self) {
        // Qt may still be drawing the last picture.
        self.gpu.finish();
        self.stage.release(&self.gpu);
        self.target = None;
        self.old.clear();
        self.gpu.finish();
    }

    /// A target of `size`; true when it is new and so still empty.
    fn fit(&mut self, size: [u32; 2]) -> bool {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ride"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let new = Picked {
            texture,
            view,
            size,
        };
        let old = self.target.replace(new);
        self.old.extend(old.map(|old| (old.texture, OUTLIVES)));
        true
    }

    fn draw(&mut self, journey: &mut Journey, size: [u32; 2]) -> Drawn {
        let fresh = self.fit(size);
        let arrived = journey.pictures.arrived();
        journey.dirty |= fresh || !arrived.is_empty();
        self.hang(arrived);
        if !journey.due() {
            return self.shown(journey, 0.0);
        }

        // By the processor: the interface must stay usable between two pictures.
        let since = journey
            .drawn
            .map(|(at, took)| (at.elapsed().as_secs_f32(), took));
        if let Some((since, took)) = since
            && self.gpu.software
            && !fresh
            && since < REST * took
        {
            return self.shown(journey, REST * took - since);
        }

        let seconds = journey.pace(since.map(|(since, _)| since));
        let took = self.render(journey, seconds);
        journey.drawn = Some((Instant::now(), took));
        journey.frames += 1;
        let rest = if self.gpu.software { REST * took } else { 0.0 };
        self.shown(journey, rest)
    }

    fn hang(&mut self, pictures: Vec<(u32, Picture)>) {
        for (id, picture) in pictures {
            if let Err(why) = self.stage.picture(id, picture) {
                log::warn!("no picture {id}: {why:?}");
            }
        }
    }

    /// Hands in what the stage misses, and draws on until all is on the card.
    fn complete(&mut self, journey: &mut Journey) {
        if self.stage.queued() == 0 {
            let again = journey.pictures.again(&self.stage.wanted());
            self.hang(again);
        }
        journey.dirty |= self.stage.queued() > 0;
    }

    /// Draws one picture; the seconds it took where the processor drew it.
    fn render(&mut self, journey: &mut Journey, seconds: f32) -> f32 {
        let begun = Instant::now();
        let setting = journey.step(seconds);
        let Some(target) = &self.target else {
            return 0.0;
        };
        let aspect = target.size[0] as f32 / target.size[1] as f32;
        let shot = Shot {
            view: journey.ride.view(aspect),
            target: &target.view,
            size: target.size,
        };
        let now = Now {
            props: journey.ride.props(),
            setting: &setting,
            sound: &journey.ear.sound,
            time: journey.ride.time(),
        };
        let mut orders = self.gpu.device.create_command_encoder(&Default::default());
        self.stage.draw(&self.gpu, &mut orders, &[shot], &now);
        // Ready for Qt's shaders; Qt submits to the same queue afterwards.
        orders.transition_resources(
            std::iter::empty(),
            std::iter::once(wgpu::TextureTransition {
                texture: &target.texture,
                selector: None,
                state: wgpu::TextureUses::RESOURCE,
            }),
        );
        self.gpu.queue.submit([orders.finish()]);
        self.stage.sent(&self.gpu);
        self.complete(journey);
        self.old.retain_mut(|(_, frames)| {
            *frames -= 1;
            *frames > 0
        });

        if self.gpu.software {
            self.gpu.finish();
            return begun.elapsed().as_secs_f32();
        }
        if let Some(ms) = self.stage.cost()
            && self.governor.note(ms, seconds)
        {
            self.stage.refine(&self.gpu, self.governor.quality());
        }
        0.0
    }

    /// The picture as it is, and when the next is wanted: `rest` s from now.
    fn shown(&self, journey: &Journey, rest: f32) -> Drawn {
        let image = self.target.as_ref().map(|t| Gpu::image(&t.texture));
        // Nothing to draw, but a picture on its way: come back for it.
        let waits = !journey.due() && journey.pictures.coming();
        let rest = if waits { LOOK_AGAIN } else { rest };
        Drawn {
            image: image.map_or(0, Handle::as_raw),
            world: journey.world().map_or(-1, |kind| kind as i32),
            wait_ms: (rest * 1000.0).ceil() as u32,
            frames: journey.frames,
            moving: journey.due() || waits,
            failed: false,
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn klang_journey_new() -> *mut Journey {
    Box::into_raw(Box::default())
}

/// # Safety
/// `journey` comes from `klang_journey_new` and is not used afterwards.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_free(journey: *mut Journey) {
    drop(unsafe { Box::from_raw(journey) });
}

/// # Safety
/// `journey` comes from `klang_journey_new`; the texts of `told` live during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_tell(journey: *mut Journey, told: &Told) {
    let journey = unsafe { &mut *journey };
    // SAFETY: see above.
    unsafe {
        journey.tell(Text::Stops, told.stops.text());
        journey.tell(Text::Line, told.line.text());
        journey.tell(Text::Spectrum, told.spectrum.text());
    }
    let levels = Levels {
        level: told.level,
        low: told.low,
        mid: told.mid,
        high: told.high,
        beats: told.beats,
    };
    journey.hears(levels, told.running);
    let motion = if told.motion {
        Motion::Full
    } else {
        Motion::Reduced
    };
    journey.looks(motion, Vec2::new(told.lean_x, told.lean_y));
}

/// Level, low, mid, high and spectrum as `klang_journey_sound` last got them: the item
/// keeps its journey to itself.
#[cfg(test)]
pub(crate) static SOUNDED: std::sync::Mutex<Option<([f32; 4], String)>> =
    std::sync::Mutex::new(None);

/// # Safety
/// As `klang_journey_tell`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_sound(journey: *mut Journey, sound: &Sounded) {
    let journey = unsafe { &mut *journey };
    // SAFETY: see above.
    journey.tell(Text::Spectrum, unsafe { sound.spectrum.text() });
    #[cfg(test)]
    {
        let levels = [sound.level, sound.low, sound.mid, sound.high];
        let spectrum = unsafe { sound.spectrum.text() }.to_string();
        *SOUNDED.lock().unwrap() = Some((levels, spectrum));
    }
    journey.sounds(Levels {
        level: sound.level,
        low: sound.low,
        mid: sound.mid,
        high: sound.high,
        ..Default::default()
    });
}

/// The item went out of sight.
///
/// # Safety
/// `journey` comes from `klang_journey_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_rest(journey: *mut Journey) {
    unsafe { &mut *journey }.rest();
}

/// The next sign to paint: its order and title (valid until the next call); null: none.
///
/// # Safety
/// `journey` comes from `klang_journey_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_sign(journey: *mut Journey, title: &mut Utf8) -> *mut Order {
    let journey = unsafe { &mut *journey };
    let Some((slot, text)) = journey.sign() else {
        return std::ptr::null_mut();
    };
    *title = Utf8 {
        data: text.as_ptr(),
        len: text.len(),
    };
    Box::into_raw(Box::new(journey.pictures.order(slot)))
}

/// The order for the cover of the song heard.
///
/// # Safety
/// `journey` comes from `klang_journey_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_cover(journey: *mut Journey) -> *mut Order {
    let journey = unsafe { &mut *journey };
    Box::into_raw(Box::new(journey.pictures.order(COVER)))
}

/// Takes the order; on any thread.
///
/// # Safety
/// `order` comes from one of the two above and is not used again; `pixels` holds
/// `width * height * 4` bytes of straight RGBA.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_order_fill(
    order: *mut Order,
    width: u32,
    height: u32,
    pixels: *const u8,
) {
    let order = unsafe { Box::from_raw(order) };
    let bytes = width as usize * height as usize * 4;
    let pixels = unsafe { std::slice::from_raw_parts(pixels, bytes) };
    order.fill(width, height, pixels);
}

/// # Safety
/// `journey` comes from `klang_journey_new`; `device` is Qt's on this, its render thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_draw(
    journey: *mut Journey,
    device: &Device,
    width: u32,
    height: u32,
    refresh: f32,
) -> Drawn {
    let journey = unsafe { &mut *journey };
    CORE.with_borrow_mut(|core| {
        // SAFETY: see above.
        let begin = || unsafe { Made::begin(device, refresh) };
        match Made::of(core, device.device, begin) {
            Made::Ready(core) => {
                core.governor.aim(budget(refresh));
                core.draw(journey, [width, height])
            }
            Made::Making(_) => Drawn {
                world: -1,
                wait_ms: MAKING_MS,
                moving: true,
                ..Default::default()
            },
            Made::Never(_) => Drawn {
                world: -1,
                failed: true,
                ..Default::default()
            },
        }
    })
}

thread_local! {
    /// Items' pictures on screen, on the render thread.
    static SHOWN: Cell<u32> = const { Cell::new(0) };
}

#[unsafe(no_mangle)]
extern "C" fn klang_stage_claim() {
    SHOWN.set(SHOWN.get() + 1);
}

/// A picture is gone; with the last one the engine gives its buffers back.
#[unsafe(no_mangle)]
extern "C" fn klang_stage_release() {
    SHOWN.set(SHOWN.get().saturating_sub(1));
    if SHOWN.get() > 0 {
        return;
    }
    CORE.with_borrow_mut(|core| {
        if let Some(Made::Ready(core)) = core {
            core.release();
        }
    });
}

/// Qt's device is about to go: the engine goes before it.
#[unsafe(no_mangle)]
extern "C" fn klang_stage_forget() {
    CORE.with_borrow_mut(|core| *core = None);
}

#[cfg(test)]
mod tests;
