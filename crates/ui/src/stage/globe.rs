//! What is only the globe's: its atlas as the theatre's show, its place for an engine, and
//! what `globe_item.cpp` calls.

use std::time::{Instant, SystemTime};

use klang_buehne::globe::Globe;
use klang_buehne::props::Props;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::Sound;
use klang_buehne::view::View;

use super::made::Slot;
use super::pace::Pacer;
use super::theatre::{Show, Theatre};
use super::{Device, Drawn, Utf8};
use crate::atlas::{Atlas, Build, Motion};
use crate::pictures::{Order, Pictures};

/// Until the next look whether the globe is built.
const BUILDING_MS: u32 = 30;

impl Show for Atlas {
    fn scene() -> Box<dyn Scene> {
        Box::new(Globe::new(Vec::new()))
    }

    fn step(&mut self, seconds: f32) -> Setting {
        Atlas::step(self, seconds, SystemTime::now()).expect("drawn only with a globe")
    }

    fn view(&self, _aspect: f32) -> View {
        self.globe().expect("drawn only with a globe").view()
    }

    fn props(&self) -> &Props {
        Atlas::props(self)
    }

    fn generation(&self) -> u64 {
        Atlas::generation(self)
    }

    fn renewed(&mut self) {
        self.rename();
    }

    fn sound(&self) -> &Sound {
        Atlas::sound(self)
    }

    fn time(&self) -> f32 {
        Atlas::time(self)
    }

    fn pictures(&mut self) -> &mut Pictures {
        &mut self.pictures
    }

    fn due(&self) -> bool {
        Atlas::due(self)
    }

    fn soil(&mut self) {
        self.touch();
    }

    fn pace(&self, since: Option<f32>) -> f32 {
        Atlas::pace(self, since)
    }

    fn last(&self) -> Option<(Instant, f32)> {
        self.drawn
    }

    fn drew(&mut self, begun: Instant, took: f32) {
        self.drawn = Some((begun, took));
        self.frames += 1;
    }

    fn pacer(&mut self) -> &mut Pacer {
        &mut self.pacer
    }

    fn frames(&self) -> u32 {
        self.frames
    }
}

thread_local! {
    static SLOT: Slot<Theatre<Atlas>> = const { Slot::new() };
}

/// Qt's device is about to go: the engine goes before it.
pub(super) fn forget(device: u64) {
    SLOT.with(|slot| slot.forget(device));
}

#[unsafe(no_mangle)]
extern "C" fn klang_globe_claim() {
    SLOT.with(Slot::claim);
}

#[unsafe(no_mangle)]
extern "C" fn klang_globe_release(device: u64, key: u64) {
    SLOT.with(|slot| slot.release(device, key));
}

/// The item's properties, as `globe_item.cpp` passes them on.
#[repr(C)]
struct Told {
    chosen: Utf8,
    level: f32,
    playing: bool,
    motion: bool,
    beside: f32,
}

/// The eye: degrees north and east, radii above the ground.
#[repr(C)]
struct Eye {
    lat: f32,
    lon: f32,
    height: f32,
}

// Every `atlas` comes from `klang_atlas_new` and is used by one thread at a time: the GUI's,
// or the render thread's while the GUI's waits for it.

#[unsafe(no_mangle)]
extern "C" fn klang_atlas_new() -> *mut Atlas {
    Box::into_raw(Box::default())
}

/// # Safety
/// `atlas` is not used afterwards.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_free(atlas: *mut Atlas) {
    drop(unsafe { Box::from_raw(atlas) });
}

/// # Safety
/// As above; the text of `told` lives during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_tell(atlas: *mut Atlas, told: &Told) {
    let atlas = unsafe { &mut *atlas };
    let motion = if told.motion {
        Motion::Full
    } else {
        Motion::Reduced
    };
    // SAFETY: see above.
    atlas.beside(told.beside);
    atlas.told(
        unsafe { told.chosen.text() },
        told.playing,
        told.level,
        motion,
    );
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_look(atlas: *mut Atlas, eye: &Eye) {
    let atlas = unsafe { &mut *atlas };
    atlas.camera.look(klang_buehne::globe::Eye {
        lat: eye.lat,
        lon: eye.lon,
        height: eye.height,
    });
    atlas.touch();
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_eye(atlas: *const Atlas) -> Eye {
    let eye = unsafe { &*atlas }.camera.eye();
    Eye {
        lat: eye.lat,
        lon: eye.lon,
        height: eye.height,
    }
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_drag(atlas: *mut Atlas, dx: f32, dy: f32) {
    let atlas = unsafe { &mut *atlas };
    atlas.camera.drag(dx, dy);
    atlas.touch();
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_glide(atlas: *mut Atlas, vx: f32, vy: f32) {
    let atlas = unsafe { &mut *atlas };
    atlas.camera.glide(vx, vy);
    atlas.touch();
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_zoom(atlas: *mut Atlas, factor: f32) {
    let atlas = unsafe { &mut *atlas };
    atlas.camera.zoom(factor);
    atlas.touch();
}

/// # Safety
/// As above; `id` lives during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_fly(atlas: *mut Atlas, id: Utf8) {
    // SAFETY: see above.
    unsafe { &mut *atlas }.fly(unsafe { id.text() });
}

/// The id of the place on the same spot, valid until the next call.
///
/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_twin(atlas: *const Atlas, id: Utf8) -> Utf8 {
    // SAFETY: see above.
    Utf8::of(unsafe { &*atlas }.twin(unsafe { id.text() }))
}

/// The id of a place, valid until the next call.
///
/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_place_at(atlas: *mut Atlas, x: f32, y: f32, reach: f32) -> Utf8 {
    Utf8::of(unsafe { &mut *atlas }.place_at(x, y, reach))
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_under_cross(atlas: *mut Atlas, reach: f32) -> Utf8 {
    Utf8::of(unsafe { &mut *atlas }.under_cross(reach))
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_moving(atlas: *const Atlas) -> bool {
    unsafe { &*atlas }.camera.moving()
}

/// Something changed that only the clock knows: the sun.
///
/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_tick(atlas: *mut Atlas) {
    unsafe { &mut *atlas }.touch();
}

/// The item went out of sight.
///
/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_rest(atlas: *mut Atlas) {
    unsafe { &mut *atlas }.drawn = None;
}

/// # Safety
/// As above; `places` lives during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_order(atlas: *mut Atlas, places: Utf8) -> *mut Build {
    // SAFETY: see above.
    let build = unsafe { &mut *atlas }.order(unsafe { places.text() });
    Box::into_raw(Box::new(build))
}

/// # Safety
/// `build` comes from `klang_atlas_order`; so for the three below, on any one thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_build_len(build: *const Build) -> usize {
    unsafe { &*build }.names().len()
}

/// # Safety
/// As above; the text is valid while `build` is.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_build_name(build: *const Build, i: usize) -> Utf8 {
    let names = unsafe { &*build }.names();
    Utf8::of(names.get(i).map_or("", String::as_str))
}

/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_build_shape(build: *mut Build, i: usize, shape: f32) {
    unsafe { &mut *build }.shape(i, shape);
}

/// # Safety
/// As above; `build` is not used afterwards.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_build_finish(build: *mut Build) {
    unsafe { Box::from_raw(build) }.finish();
}

/// The next name to paint: its order and text (valid until the next call); null: none.
///
/// # Safety
/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_name(atlas: *mut Atlas, text: &mut Utf8) -> *mut Order {
    let Some((order, name)) = unsafe { &mut *atlas }.name() else {
        return std::ptr::null_mut();
    };
    *text = Utf8::of(name);
    Box::into_raw(Box::new(order))
}

/// # Safety
/// `order` was handed out as a box and is not used again; `coverage` holds
/// `width * height` bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_order_ink(
    order: *mut Order,
    width: u32,
    height: u32,
    coverage: *const u8,
) {
    let order = unsafe { Box::from_raw(order) };
    let bytes = width as usize * height as usize;
    order.ink(width, height, unsafe {
        std::slice::from_raw_parts(coverage, bytes)
    });
}

/// # Safety
/// As above; `device` is Qt's on this, its render thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_atlas_draw(
    atlas: *mut Atlas,
    device: &Device,
    width: u32,
    height: u32,
    refresh: f32,
    limit: u32,
) -> Drawn {
    let atlas = unsafe { &mut *atlas };
    atlas.pacer.limit(limit);
    atlas.take();
    if atlas.globe().is_none() {
        return Drawn {
            wait_ms: BUILDING_MS,
            moving: atlas.building(),
            ..Default::default()
        };
    }
    atlas.frame(width as f32 / height as f32);
    let mut drawn = SLOT.with(|slot| {
        // SAFETY: see above.
        unsafe {
            slot.draw(device, refresh, |theatre| {
                theatre.draw(atlas, [width, height], refresh)
            })
        }
    });
    // Another globe on its way: look for it.
    drawn.moving |= atlas.building();
    drawn
}
