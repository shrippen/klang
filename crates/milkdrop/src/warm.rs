//! Fills the driver's shader cache ahead of the first `Show`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use lactea::Engine;

use crate::show::{STACK, WARM_FPS, config};

/// Builds an engine on a second device of its own and drops it. Blocks until then: call it
/// from a thread before `Show::new` is needed.
///
/// Call it only once the window's Vulkan instance exists. The Vulkan loader has two races, and
/// with them the picture tests died of SIGSEGV in 8 of 25 runs:
/// - two instances made at once (in `loader_icd_scan`);
/// - a device named while another comes or goes. So this one asks for no names, and no other
///   device may meanwhile (debug builds of `wgpu::Instance::default` do). Qt's has none.
pub fn warm(format: wgpu::TextureFormat) {
    let body = move || match catch_unwind(AssertUnwindSafe(|| build(format))) {
        Ok(Ok(())) => {}
        Ok(Err(why)) => log::warn!("milkdrop: not warmed: {why}"),
        Err(_) => log::warn!("milkdrop: not warmed: it panicked"),
    };
    let thread = std::thread::Builder::new()
        .name("milkdrop warm".into())
        .stack_size(STACK)
        .spawn(body);
    if let Err(why) = thread.map(|t| t.join()) {
        log::warn!("milkdrop: not warmed: {why}");
    }
}

fn build(format: wgpu::TextureFormat) -> Result<(), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        flags: wgpu::InstanceFlags::empty(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .map_err(|e| e.to_string())?;
    // the pipelines do not depend on the size
    Engine::new(&device, &queue, config(format, (64, 64), 0, WARM_FPS))
        .map_err(|e| e.to_string())?;
    Ok(())
}
