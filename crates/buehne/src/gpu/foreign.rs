//! The engine on a device somebody else made, by plain Vulkan calls: as `Gpu::needs` says, and
//! as Qt does it. And a card whose driver says it is lost.

use std::ffi::{CStr, c_void};
use std::sync::OnceLock;

use super::*;
use crate::quality::Quality;
use crate::ride::Ride;
use crate::scene::Scene;
use crate::sound::Ear;
use crate::stage::{Now, Stage};
use crate::still::still;

const SIZE: [u32; 2] = [96, 64];

/// How the device is described.
#[derive(Clone, Copy, Debug)]
enum Maker {
    /// By `Gpu::needs`.
    Needs,
    /// As Qt 6.12 does (`QRhiVulkan::create`): all features but the robust ones, and the
    /// extensions named to it that are there.
    Qt,
}

/// A device of our own making. It outlives the `Gpu` on it.
struct Made {
    // The library's functions live as long as this.
    _entry: ash::Entry,
    instance: ash::Instance,
    device: ash::Device,
    handles: Handles,
}

impl Drop for Made {
    /// Would fail if wgpu had destroyed them.
    fn drop(&mut self) {
        // SAFETY: made here, and nothing uses them any more.
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

/// The names of `found`.
fn names(found: &[vk::ExtensionProperties]) -> Vec<&CStr> {
    let names = found.iter().map(|e| e.extension_name_as_c_str());
    names.collect::<Result<_, _>>().expect("names")
}

impl Made {
    /// On the card called `card`.
    fn new(maker: Maker, card: &str) -> Self {
        const API: u32 = vk::API_VERSION_1_3;
        const SURFACE: &CStr = ash::khr::surface::NAME;
        // SAFETY: plain calls with live handles; what the descriptions point to outlives them.
        unsafe {
            let entry = ash::Entry::load().expect("Vulkan");
            let there = entry.enumerate_instance_extension_properties(None);
            let there = there.expect("extensions");
            let surface: Vec<_> = names(&there)
                .into_iter()
                .filter(|n| *n == SURFACE)
                .collect();
            let surface: Vec<_> = surface.iter().map(|n| n.as_ptr()).collect();
            let app = vk::ApplicationInfo::default().api_version(API);
            let what = vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_extension_names(&surface);
            let instance = entry.create_instance(&what, None).expect("an instance");

            let named = |c: &vk::PhysicalDevice| {
                let known = instance.get_physical_device_properties(*c);
                known
                    .device_name_as_c_str()
                    .is_ok_and(|n| n.to_str() == Ok(card))
            };
            let cards = instance.enumerate_physical_devices().expect("cards");
            let card = cards.into_iter().find(named).expect("the engine's card");
            let device = match maker {
                Maker::Needs => by_needs(&instance, API, card),
                Maker::Qt => as_qt(&instance, card),
            };
            let handles = Handles {
                instance: instance.handle(),
                api: API,
                card,
                device: device.handle(),
                family: 0,
                queue: 0,
            };
            Self {
                _entry: entry,
                instance,
                device,
                handles,
            }
        }
    }
}

/// # Safety
/// The handles are live and belong together.
unsafe fn by_needs(instance: &ash::Instance, api: u32, card: vk::PhysicalDevice) -> ash::Device {
    let queues = [vk::DeviceQueueCreateInfo::default().queue_priorities(&[1.0])];
    // SAFETY: as the caller says.
    unsafe {
        let mut needs = Gpu::needs(instance.handle(), api, card).expect("needs");
        let names: Vec<_> = needs.extensions.iter().map(|e| e.as_ptr()).collect();
        let what = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&names);
        let what = needs.features.add_to_device_create(what);
        instance.create_device(card, &what, None).expect("a device")
    }
}

/// # Safety
/// As `by_needs`.
unsafe fn as_qt(instance: &ash::Instance, card: vk::PhysicalDevice) -> ash::Device {
    let queues = [vk::DeviceQueueCreateInfo::default().queue_priorities(&[1.0])];
    let mut first = vk::PhysicalDeviceVulkan11Features::default();
    let mut second = vk::PhysicalDeviceVulkan12Features::default();
    let mut third = vk::PhysicalDeviceVulkan13Features::default();
    let mut all = vk::PhysicalDeviceFeatures2::default()
        .push_next(&mut first)
        .push_next(&mut second)
        .push_next(&mut third);
    // SAFETY: as the caller says.
    let there = unsafe {
        instance.get_physical_device_features2(card, &mut all);
        instance.enumerate_device_extension_properties(card)
    };
    let mut core = all.features;
    core.robust_buffer_access = vk::FALSE;
    third.robust_image_access = vk::FALSE;
    // Out of the chain they were asked in, for that of the device.
    first.p_next = std::ptr::null_mut();
    second.p_next = std::ptr::null_mut();
    third.p_next = std::ptr::null_mut();

    let there = there.expect("extensions");
    let mut names = names(&there);
    names.retain(|n| {
        *n == ash::khr::swapchain::NAME || EXTENSIONS.iter().any(|e| n.to_str() == Ok(e))
    });
    let names: Vec<_> = names.iter().map(|n| n.as_ptr()).collect();
    let mut all = vk::PhysicalDeviceFeatures2::default().features(core);
    let what = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .enabled_extension_names(&names)
        .push_next(&mut first)
        .push_next(&mut second)
        .push_next(&mut third)
        .push_next(&mut all);
    // SAFETY: as the caller says.
    unsafe { instance.create_device(card, &what, None) }.expect("a device")
}

/// The card the engine takes for its own; None where tests may do without.
fn own() -> Option<Gpu> {
    crate::turn::wait();
    match Gpu::own() {
        Ok(gpu) => Some(gpu),
        Err(why) => {
            let skip = std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip");
            assert!(skip, "no Vulkan: {why}");
            None
        }
    }
}

/// A frame of the ride as it begins.
fn picture(gpu: &Gpu, stage: &mut Stage, ride: &mut Ride) -> Result<Vec<u8>, String> {
    let sound = Ear::default().sound;
    let setting = ride.step(1.0 / 60.0, &sound);
    let now = Now {
        props: ride.props(),
        setting: &setting,
        sound: &sound,
        time: ride.time(),
    };
    still(gpu, stage, &[Ride::seat()], SIZE, &now).map(|mut all| all.remove(0))
}

fn first(gpu: &Gpu) -> Vec<u8> {
    gpu.device
        .on_uncaptured_error(Arc::new(|error| panic!("{error}")));
    let mut ride = Ride::default();
    let mut stage = Stage::new(gpu, &ride, Quality::HIGH).expect("a stage");
    picture(gpu, &mut stage, &mut ride).expect("a picture")
}

#[test]
fn a_device_made_elsewhere_draws_the_same() {
    let Some(own) = own() else { return };
    let wanted = first(&own);
    assert!(wanted.iter().any(|&v| v > 40));
    for maker in [Maker::Needs, Maker::Qt] {
        let made = Made::new(maker, &own.name);
        // SAFETY: made as the contract says; one thread; `made` outlives the engine.
        let gpu = unsafe { Gpu::adopt(&made.handles) }.expect("the engine");
        assert_eq!(gpu.name, own.name);
        assert!(first(&gpu) == wanted, "another picture: {maker:?}");
        gpu.finish();
    }
}

#[test]
fn a_maker_who_takes_names_gets_all_of_them() {
    let Some(own) = own() else { return };
    let made = Made::new(Maker::Qt, &own.name);
    let from = &made.handles;
    // SAFETY: live handles.
    let needs = unsafe { Gpu::needs(from.instance, from.api, from.card) }.expect("needs");
    for name in needs.extensions {
        let known = EXTENSIONS.iter().any(|e| name.to_str() == Ok(e));
        assert!(known || name == ash::khr::swapchain::NAME, "{name:?}");
    }
}

#[test]
fn an_older_vulkan_is_refused() {
    let Some(own) = own() else { return };
    let made = Made::new(Maker::Qt, &own.name);
    let old = Handles {
        api: vk::API_VERSION_1_1,
        ..made.handles
    };
    // SAFETY: live handles.
    assert!(unsafe { Gpu::adopt(&old) }.is_err());
}

// ---- a lost card ----------------------------------------------------------------------------

/// Whether the driver says from now on that the card is lost.
static GONE: AtomicBool = AtomicBool::new(false);
static STATUS: OnceLock<vk::PFN_vkGetFenceStatus> = OnceLock::new();

/// Whether a frame is done: what wgpu asks after every submit.
unsafe extern "system" fn status(device: vk::Device, fence: vk::Fence) -> vk::Result {
    match STATUS.get() {
        // SAFETY: the driver's own function, with what its caller hands in.
        Some(real) if !GONE.load(Ordering::Acquire) => unsafe { real(device, fence) },
        _ => vk::Result::ERROR_DEVICE_LOST,
    }
}

#[test]
fn a_card_its_driver_calls_lost_costs_no_panic() {
    let Some(own) = own() else { return };
    let made = Made::new(Maker::Needs, &own.name);
    let from = &made.handles;
    let ask = made.instance.fp_v1_0().get_device_proc_addr;
    // SAFETY: as in `adopt`; the functions are the driver's but for the one replaced, which
    // has the type its name says.
    let gpu = unsafe {
        let load = |name: &CStr| -> *const c_void {
            let real = ask(from.device, name.as_ptr());
            if name == c"vkGetFenceStatus" {
                let real = real.expect("a function of Vulkan 1.0");
                let _ = STATUS.set(std::mem::transmute::<
                    unsafe extern "system" fn(),
                    vk::PFN_vkGetFenceStatus,
                >(real));
                return status as *const c_void;
            }
            real.map_or(std::ptr::null(), |f| f as *const c_void)
        };
        let device = ash::Device::load_with(load, from.device);
        let met = Met::new(from.instance, from.api, from.card).expect("the card");
        Gpu::on(&met, device, from).expect("the engine")
    };
    let mut ride = Ride::default();
    let mut stage = Stage::new(&gpu, &ride, Quality::PLAIN).expect("a stage");
    picture(&gpu, &mut stage, &mut ride).expect("a picture");
    assert!(!gpu.lost());

    GONE.store(true, Ordering::Release);
    assert!(picture(&gpu, &mut stage, &mut ride).is_err());
    assert!(gpu.lost(), "nobody is told");
    assert!(picture(&gpu, &mut stage, &mut ride).is_err());
    stage.release(&gpu);
    gpu.finish();
}
