//! The painter: a wgpu device, taken from Qt or its own, and the scene drawn on it.
//! The C++ side (`pane.cpp`) calls it on Qt's render thread only.

use std::time::Instant;

use ash::vk;
use wgpu::hal::api::Vulkan;
use wgpu::hal::vulkan as hal;

use crate::link::{self, Handles};
use crate::measure::{self, Part};
use crate::room::Room;
use crate::target::{Target, Timer, Triangle};

/// How the picture reaches the window. Same numbers as `Way` in `pane.h`.
#[derive(Clone, Copy)]
pub enum Way {
    /// wgpu draws on Qt's own Vulkan device; Qt samples the texture where it lies.
    Shared = 0,
    /// wgpu draws on a device of its own; the picture travels through main memory.
    Copied = 1,
    /// wgpu draws on a device of its own; Qt's OpenGL samples the same memory.
    Linked = 2,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Scene {
    Triangle = 0,
    Room = 1,
}

/// What changes from frame to frame.
#[derive(Clone, Copy)]
pub struct Moment {
    pub time: f32,
    pub level: f32,
}

enum Drawn {
    Triangle(Triangle),
    Room(Box<Room>),
}

/// The device's handles as Qt gives them.
struct QtDevice {
    instance: vk::Instance,
    api: u32,
    card: vk::PhysicalDevice,
    device: vk::Device,
    family: u32,
    queue: u32,
}

/// So many frames a texture outlives its last use. Qt has up to three on their way, and
/// wgpu does not know of them: it would free the texture under Qt's last frame.
const OUTLIVES: u32 = 4;

pub struct Painter {
    drawn: Drawn,
    target: Option<Target>,
    /// Textures of an old size, each with the frames it still has to live.
    old: Vec<(Target, u32)>,
    timer: Option<Timer>,
    queue: wgpu::Queue,
    device: wgpu::Device,
}

/// Timestamps where the card has them: they tell what our passes cost it.
fn wanted(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::TIMESTAMP_QUERY
}

pub fn describe(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        required_features: wanted(adapter),
        ..Default::default()
    }
}

/// wgpu on Qt's device. Qt keeps owning it: the empty callbacks tell wgpu not to destroy it.
///
/// wgpu judges by what the card can do, not by what Qt switched on: it believes in
/// `robustBufferAccess2` and `robustImageAccess`, which Qt leaves off, and omits its own
/// bounds checks for buffers and images. The shaders
/// here stay in bounds; an engine must have wgpu keep the checks or Qt take wgpu's device.
///
/// # Safety
/// `qt` holds live handles that outlive what is returned; the caller runs on the thread
/// that submits to Qt's queue.
unsafe fn adopt(qt: &QtDevice) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    unsafe {
        let entry = ash::Entry::load().expect("Vulkan is there: Qt runs on it");
        let raw = ash::Instance::load(entry.static_fn(), qt.instance);
        let instance = hal::Instance::from_raw(
            entry,
            raw.clone(),
            qt.api,
            0,
            None,
            Vec::new(),
            wgpu::InstanceFlags::empty(),
            Default::default(),
            false,
            Default::default(),
            None,
            Some(Box::new(|| {})),
        )
        .expect("Qt's instance suits wgpu");
        let exposed = instance
            .expose_adapter(qt.card)
            .expect("Qt's card suits wgpu");
        let instance = wgpu::Instance::from_hal::<Vulkan>(instance);
        let extensions = exposed
            .adapter
            .required_device_extensions(exposed.features & wgpu::Features::TIMESTAMP_QUERY);
        log::info!("wgpu asks for {extensions:?}");
        let adapter = instance.create_adapter_from_hal::<Vulkan>(exposed);

        let what = describe(&adapter);
        let open = adapter
            .as_hal::<Vulkan>()
            .expect("a Vulkan adapter")
            .device_from_raw(
                ash::Device::load(raw.fp_v1_0(), qt.device),
                Some(Box::new(|| {})),
                &extensions,
                what.required_features,
                &what.required_limits,
                &what.memory_hints,
                qt.family,
                qt.queue,
            )
            .expect("Qt's device suits wgpu");
        let (device, queue) = adapter
            .create_device_from_hal::<Vulkan>(open, &what)
            .expect("wgpu takes Qt's device");
        (adapter, device, queue)
    }
}

/// wgpu on a device of its own.
fn own() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("a card with Vulkan");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&describe(&adapter))).expect("a device");
    (adapter, device, queue)
}

impl Painter {
    fn new(
        (adapter, device, queue): (wgpu::Adapter, wgpu::Device, wgpu::Queue),
        scene: Scene,
        begun: Instant,
    ) -> Self {
        let drawn = match scene {
            Scene::Triangle => Drawn::Triangle(Triangle::new(&device)),
            Scene::Room => Drawn::Room(Box::new(Room::new(&device))),
        };
        let timer = (!wanted(&adapter).is_empty()).then(|| Timer::new(&device, &queue));
        let info = adapter.get_info();
        measure::ready(
            format!("{} ({})", info.name, info.driver_info),
            begun.elapsed(),
        );
        Self {
            drawn,
            target: None,
            old: Vec::new(),
            timer,
            queue,
            device,
        }
    }

    fn replace(&mut self, target: Target) {
        let old = self.target.replace(target);
        self.old.extend(old.map(|old| (old, OUTLIVES)));
    }

    /// A new picture of that size in shared memory, for OpenGL to take over.
    fn link(&mut self, size: (u32, u32)) -> Handles {
        measure::sized(size);
        let (target, handles) = Target::linked(&self.device, size);
        self.replace(target);
        handles
    }

    /// Draws into the target and leaves it ready for Qt to sample.
    fn draw(&mut self, size: (u32, u32), moment: Moment, pixels: Option<&mut [u8]>) {
        let begun = Instant::now();
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            measure::sized(size);
            self.replace(Target::new(&self.device, size));
        }
        self.old.retain_mut(|(_, frames)| {
            *frames -= 1;
            *frames > 0
        });
        let Some(target) = &mut self.target else {
            return;
        };

        let mut orders = self.device.create_command_encoder(&Default::default());
        if let Some(timer) = &self.timer {
            timer.begin(&mut orders);
        }
        match &mut self.drawn {
            Drawn::Triangle(triangle) => triangle.draw(&mut orders, target),
            Drawn::Room(room) => room.draw(&self.device, &self.queue, &mut orders, target, moment),
        }
        if let Some(timer) = &mut self.timer {
            timer.end(&mut orders);
        }
        match pixels {
            Some(pixels) => target.fetch(&self.device, &self.queue, orders, pixels),
            None => {
                target.hand_over(&mut orders);
                if let Some(link) = &mut target.link {
                    link.join(&self.queue);
                }
                self.queue.submit([orders.finish()]);
            }
        }
        measure::add(Part::Draw, begun.elapsed().as_secs_f64() * 1e3);

        if let Some(timer) = &mut self.timer {
            timer.read(&self.device);
        }
    }
}

impl Drop for Painter {
    /// The card must be done with our frames and Qt's before the textures go.
    fn drop(&mut self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        // SAFETY: on the render thread, the only one that submits to this device.
        unsafe {
            if let Some(device) = self.device.as_hal::<Vulkan>() {
                let _ = device.raw_device().device_wait_idle();
            }
        }
    }
}

fn scene_of(number: i32) -> Scene {
    if number == Scene::Triangle as i32 {
        return Scene::Triangle;
    }
    Scene::Room
}

/// # Safety
/// The handles are those of Qt's scene graph, alive until `painter_free`.
#[unsafe(no_mangle)]
unsafe extern "C" fn painter_shared(
    instance: vk::Instance,
    api: u32,
    card: vk::PhysicalDevice,
    device: vk::Device,
    family: u32,
    queue: u32,
    scene: i32,
) -> *mut Painter {
    let begun = Instant::now();
    let qt = QtDevice {
        instance,
        api,
        card,
        device,
        family,
        queue,
    };
    let painter = Painter::new(unsafe { adopt(&qt) }, scene_of(scene), begun);
    Box::into_raw(Box::new(painter))
}

#[unsafe(no_mangle)]
extern "C" fn painter_copied(scene: i32) -> *mut Painter {
    let begun = Instant::now();
    Box::into_raw(Box::new(Painter::new(own(), scene_of(scene), begun)))
}

#[unsafe(no_mangle)]
extern "C" fn painter_linked(scene: i32) -> *mut Painter {
    let begun = Instant::now();
    Box::into_raw(Box::new(Painter::new(link::open(), scene_of(scene), begun)))
}

/// # Safety
/// `painter` comes from `painter_linked`.
#[unsafe(no_mangle)]
unsafe extern "C" fn painter_link(painter: *mut Painter, width: u32, height: u32) -> Handles {
    unsafe { &mut *painter }.link((width, height))
}

/// # Safety
/// `painter` comes from `painter_shared`, `painter_copied` or `painter_linked`; `pixels` is null or holds
/// `width * height * 4` bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn painter_draw(
    painter: *mut Painter,
    width: u32,
    height: u32,
    time: f32,
    level: f32,
    pixels: *mut u8,
) -> vk::Image {
    let painter = unsafe { &mut *painter };
    let bytes = width as usize * height as usize * 4;
    let copied =
        (!pixels.is_null()).then(|| unsafe { std::slice::from_raw_parts_mut(pixels, bytes) });
    let shared = copied.is_none();
    painter.draw((width, height), Moment { time, level }, copied);

    match &painter.target {
        Some(target) if shared => target.image(),
        _ => vk::Image::null(),
    }
}

/// # Safety
/// `painter` comes from one of the three above and is not used afterwards.
#[unsafe(no_mangle)]
unsafe extern "C" fn painter_free(painter: *mut Painter) {
    drop(unsafe { Box::from_raw(painter) });
}
