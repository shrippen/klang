//! `warm` in the one situation it is made for: the window has its Vulkan device, without
//! debug names, and builds a `Show` on it meanwhile. In a file of its own, to run alone:
//! the Vulkan loader crashes when devices are named (as the other picture tests ask) or an
//! instance is made while `warm` makes its own (`warm.rs`).
//! Without a card it fails, unless `KLANG_NO_VULKAN=skip` is set.
// A test that is skipped says why.
#![allow(clippy::print_stderr)]

use klang_milkdrop::{Setup, Show, warm};

const NO_VULKAN: &str = "KLANG_NO_VULKAN";
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A device as klang's window adopts Qt's.
fn card() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        flags: wgpu::InstanceFlags::empty(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let made = pollster::block_on(instance.request_adapter(&Default::default()))
        .map_err(|e| e.to_string())
        .and_then(|adapter| {
            pollster::block_on(adapter.request_device(&Default::default()))
                .map_err(|e| e.to_string())
        });
    match made {
        Ok(made) => Some(made),
        Err(why) if std::env::var(NO_VULKAN).is_ok_and(|v| v == "skip") => {
            eprintln!("skipped, no Vulkan: {why}");
            None
        }
        Err(why) => panic!("no Vulkan: {why} (set {NO_VULKAN}=skip to skip picture tests)"),
    }
}

#[test]
fn warming_beside_a_running_window_ends() {
    // lactea needs more than the 2 MiB of a test's thread without optimisation
    let thread = std::thread::Builder::new().stack_size(8 * 1024 * 1024);
    let run = thread.spawn(|| {
        let Some((device, queue)) = card() else {
            return;
        };
        let warming = std::thread::spawn(|| warm(FORMAT));
        let setup = Setup {
            format: FORMAT,
            width: 64,
            height: 36,
            textures: Vec::new(),
            seed: 1,
            fps: 60,
        };
        Show::new(&device, &queue, setup).unwrap();
        warming.join().unwrap();
    });
    if let Err(why) = run.unwrap().join() {
        std::panic::resume_unwind(why);
    }
}
