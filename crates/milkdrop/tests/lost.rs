//! A card whose driver says it is lost, as `klang-buehne`'s `gpu/foreign.rs` has it: the
//! device is made by plain Vulkan calls, with the driver's answer to "is the frame done"
//! replaced. In a file of its own: the switch is for the whole process.
//! Without a card it fails, unless `KLANG_NO_VULKAN=skip` is set.
// A test that is skipped says why.
#![allow(clippy::print_stderr)]

use std::ffi::{CStr, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use ash::vk;
use klang_milkdrop::{Setup, Show, State};
use wgpu::hal::api::Vulkan;

const NO_VULKAN: &str = "KLANG_NO_VULKAN";
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Whether the driver says from now on that the card is lost.
static GONE: AtomicBool = AtomicBool::new(false);
static FENCE: OnceLock<vk::PFN_vkGetFenceStatus> = OnceLock::new();
static COUNTER: OnceLock<vk::PFN_vkGetSemaphoreCounterValue> = OnceLock::new();

// wgpu asks one of the two after every submit, by what the card can.
unsafe extern "system" fn status(device: vk::Device, fence: vk::Fence) -> vk::Result {
    match FENCE.get() {
        // SAFETY: the driver's own function, with what its caller hands in.
        Some(real) if !GONE.load(Ordering::Acquire) => unsafe { real(device, fence) },
        _ => vk::Result::ERROR_DEVICE_LOST,
    }
}

unsafe extern "system" fn counter(
    device: vk::Device,
    semaphore: vk::Semaphore,
    value: *mut u64,
) -> vk::Result {
    match COUNTER.get() {
        // SAFETY: the driver's own function, with what its caller hands in.
        Some(real) if !GONE.load(Ordering::Acquire) => unsafe { real(device, semaphore, value) },
        _ => vk::Result::ERROR_DEVICE_LOST,
    }
}

fn adapter() -> Option<wgpu::Adapter> {
    let instance = wgpu::Instance::default();
    match pollster::block_on(instance.request_adapter(&Default::default())) {
        Ok(adapter) => Some(adapter),
        Err(why) if std::env::var(NO_VULKAN).is_ok_and(|v| v == "skip") => {
            eprintln!("skipped, no Vulkan: {why}");
            None
        }
        Err(why) => panic!("no Vulkan: {why} (set {NO_VULKAN}=skip to skip picture tests)"),
    }
}

/// A device with `features` that obeys `GONE`.
fn device(adapter: &wgpu::Adapter, features: wgpu::Features) -> (wgpu::Device, wgpu::Queue) {
    let what = wgpu::DeviceDescriptor {
        required_features: features,
        ..Default::default()
    };
    // SAFETY: plain calls on the adapter's own instance and card; wgpu takes the device over
    // and destroys it, as no drop callback is given.
    unsafe {
        let known = adapter.as_hal::<Vulkan>().expect("Vulkan");
        let raw = known.shared_instance().raw_instance();
        let card = known.raw_physical_device();
        let extensions = known.required_device_extensions(features);
        let mut needs = known.physical_device_features(&extensions, features);
        let names: Vec<_> = extensions.iter().map(|e| e.as_ptr()).collect();
        let queues = [vk::DeviceQueueCreateInfo::default().queue_priorities(&[1.0])];
        let create = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&names);
        let create = needs.add_to_device_create(create);
        let made = raw.create_device(card, &create, None).expect("a device");

        let ask = raw.fp_v1_0().get_device_proc_addr;
        let handle = made.handle();
        let load = |name: &CStr| -> *const c_void {
            let Some(real) = ask(handle, name.as_ptr()) else {
                return std::ptr::null();
            };
            if name == c"vkGetFenceStatus" {
                let _ = FENCE.set(std::mem::transmute::<
                    unsafe extern "system" fn(),
                    vk::PFN_vkGetFenceStatus,
                >(real));
                return status as *const c_void;
            }
            if name.to_bytes().starts_with(b"vkGetSemaphoreCounterValue") {
                let _ = COUNTER.set(std::mem::transmute::<
                    unsafe extern "system" fn(),
                    vk::PFN_vkGetSemaphoreCounterValue,
                >(real));
                return counter as *const c_void;
            }
            real as *const c_void
        };
        let obedient = ash::Device::load_with(load, handle);
        let open = known
            .device_from_raw(
                obedient,
                None,
                &extensions,
                features,
                &what.required_limits,
                &what.memory_hints,
                0,
                0,
            )
            .expect("wgpu takes it");
        adapter
            .create_device_from_hal::<Vulkan>(open, &what)
            .expect("a device")
    }
}

fn show(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Show, String> {
    let setup = Setup {
        format: FORMAT,
        width: 64,
        height: 36,
        textures: Vec::new(),
        seed: 1,
        fps: 60,
    };
    Show::new(device, queue, setup)
}

fn lose_it(adapter: &wgpu::Adapter, features: wgpu::Features) {
    GONE.store(false, Ordering::Release);
    let (device, queue) = device(adapter, features);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 36,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.milk");
    std::fs::write(&path, "[preset00]\nzoom=1.01\n").unwrap();

    let mut it = show(&device, &queue).expect("a show");
    for frame in 0..5 {
        it.draw(&view, f64::from(frame) / 60.0);
    }
    GONE.store(true, Ordering::Release);
    it.load(&path);
    for frame in 5..30 {
        it.draw(&view, f64::from(frame) / 60.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(*it.state(), State::Lost, "{features:?}");
    it.load(&path);
    assert_eq!(*it.state(), State::Lost);
    let _ = it.resize(32, 18);
    it.draw(&view, 1.0);
    drop(it);
    // nobody can build on this device anymore, and hears so
    assert!(show(&device, &queue).is_err());
    // lost while a look is under way: it says so, and nothing is waited for
    GONE.store(false, Ordering::Release);
    let (device, queue) = self::device(adapter, features);
    let mut it = show(&device, &queue).expect("a show");
    let sampled = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: target.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    it.look(&sampled.create_view(&Default::default()));
    GONE.store(true, Ordering::Release);
    for _ in 0..30 {
        let _ = it.light();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(*it.state(), State::Lost, "lost with a look: {features:?}");
    assert!(!it.looking(), "still waiting for the look");
    drop(it);
    // on a new one the next show draws
    GONE.store(false, Ordering::Release);
    let (device, queue) = self::device(adapter, features);
    show(&device, &queue).expect("a show on a new card");
}

#[test]
fn a_lost_card_is_told_and_costs_no_panic() {
    let Some(adapter) = adapter() else { return };
    let thread = std::thread::Builder::new().stack_size(8 * 1024 * 1024);
    let run = thread.spawn(move || {
        let clock = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        for features in [clock, wgpu::Features::empty()] {
            lose_it(&adapter, features);
        }
    });
    if let Err(why) = run.unwrap().join() {
        std::panic::resume_unwind(why);
    }
}
