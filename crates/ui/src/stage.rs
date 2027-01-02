//! Pictures drawn in Rust on Qt's Vulkan device, for the items in `vulkan_item.cpp`.
//! Everything that touches the card happens on Qt's render thread.
//!
//! ```text
//!  VulkanItem (C++) ──► Slot (this thread's: the engine, kept while the window lives)
//!   ├ TrainRide           ├──► Made<Theatre> ──► Stage, Governor, Target
//!   │    └──► Journey (the item's: what is told, the ride) ── as the theatre's Show
//!   ├ GlobeItem           ├──► Made<Theatre> of its own
//!   │    └──► Atlas (the item's: eye, places, the globe) ── as the theatre's Show
//!   └ MilkdropItem        └──► Made<Milk> ──► one Show, a Target each item
//!        └──► Dancer (the item's: what is told)          └ Dance: which preset, when
//! ```

use std::env;

use klang_buehne::gpu;

use crate::pictures::Order;

mod dance;
mod folder;
mod globe;
mod made;
mod milk;
mod pace;
mod target;
mod theatre;
mod train;
// The card tests take turns, so the one that times has the machine.
#[cfg(test)]
#[path = "../../buehne/src/turn.rs"]
mod turn;

pub(crate) use pace::Pacer;

#[cfg(test)]
pub(crate) use milk::measure;
#[cfg(test)]
pub(crate) use train::SOUNDED;

/// Qt's renderer, chosen by the environment or here.
const BACKEND: &str = "QSG_RHI_BACKEND";
/// Extensions Qt adds to every Vulkan device it makes, `;` between them.
const QT_EXTENSIONS: &str = "QT_VULKAN_DEVICE_EXTENSIONS";

/// How Qt is to draw.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Api {
    Default,
    Vulkan,
}

unsafe extern "C" {
    /// In `stage.cpp`: registers the items, and puts Qt on Vulkan if asked (1).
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

/// Qt's device, as `vulkan_item.cpp` fills it in.
#[repr(C)]
struct Device {
    instance: u64,
    card: u64,
    device: u64,
    api: u32,
    family: u32,
    queue: u32,
}

/// What a draw left behind.
#[repr(C)]
#[derive(Default)]
struct Drawn {
    /// The Vulkan image with the picture; 0: none.
    image: u64,
    /// Another frame is wanted, after so many ms.
    wait_ms: u32,
    /// Pictures the item has drawn so far.
    frames: u32,
    moving: bool,
    failed: bool,
    /// The kind's other items in the window have news: they are to be drawn too.
    wake: bool,
}

/// A text as an item passes it on, in the layout of `vulkan_item.h`.
#[repr(C)]
struct Utf8 {
    data: *const u8,
    len: usize,
}

impl Utf8 {
    fn of(text: &str) -> Utf8 {
        Utf8 {
            data: text.as_ptr(),
            len: text.len(),
        }
    }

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

/// Takes the order; on any thread.
///
/// # Safety
/// `order` was handed out as a box and is not used again; `pixels` holds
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

/// Qt's `device` is about to go: every engine on it goes before it.
#[unsafe(no_mangle)]
extern "C" fn klang_stage_forget(device: u64) {
    train::forget(device);
    globe::forget(device);
    milk::forget(device);
}

#[cfg(test)]
mod tests;
