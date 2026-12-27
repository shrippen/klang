//! What is only the train ride's: its journey as the theatre's show, its place for an
//! engine, and what `train_ride.cpp` calls.

use std::time::Instant;

use klang_buehne::glam::Vec2;
use klang_buehne::props::Props;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::{COVER, Ride};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::Sound;
use klang_buehne::view::View;

use super::made::Slot;
use super::theatre::{Show, Theatre};
use super::{Device, Drawn};
use crate::journey::{Journey, Levels, Text};
use crate::pictures::{Order, Pictures};

impl Show for Journey {
    fn scene() -> Box<dyn Scene> {
        Box::new(Ride::default())
    }

    fn step(&mut self, seconds: f32) -> Setting {
        Journey::step(self, seconds)
    }

    fn view(&self, aspect: f32) -> View {
        self.ride.view(aspect)
    }

    fn props(&self) -> &Props {
        self.ride.props()
    }

    fn sound(&self) -> &Sound {
        &self.ear.sound
    }

    fn time(&self) -> f32 {
        self.ride.time()
    }

    fn pictures(&mut self) -> &mut Pictures {
        &mut self.pictures
    }

    fn due(&self) -> bool {
        Journey::due(self)
    }

    fn soil(&mut self) {
        self.dirty = true;
    }

    fn pace(&self, since: Option<f32>) -> f32 {
        Journey::pace(self, since)
    }

    fn last(&self) -> Option<(Instant, f32)> {
        self.drawn
    }

    fn drew(&mut self, took: f32) {
        self.drawn = Some((Instant::now(), took));
        self.frames += 1;
    }

    fn frames(&self) -> u32 {
        self.frames
    }
}

thread_local! {
    static SLOT: Slot<Theatre<Journey>> = const { Slot::new() };
}

/// Qt's device is about to go: the engine goes before it.
pub(super) fn forget() {
    SLOT.with(Slot::forget);
}

#[unsafe(no_mangle)]
extern "C" fn klang_ride_claim() {
    SLOT.with(Slot::claim);
}

#[unsafe(no_mangle)]
extern "C" fn klang_ride_release() {
    SLOT.with(Slot::release);
}

/// The sound alone, as `train_ride.cpp` passes it on between two pictures.
#[repr(C)]
struct Sounded {
    spectrum: Utf8,
    level: f32,
    low: f32,
    mid: f32,
    high: f32,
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

/// The item's properties, as `train_ride.cpp` passes them on.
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

/// The number of the heard song's world; -1: none.
///
/// # Safety
/// `journey` comes from `klang_journey_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_journey_world(journey: *const Journey) -> i32 {
    let journey = unsafe { &*journey };
    journey.world().map_or(-1, |kind| kind as i32)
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
    SLOT.with(|slot| {
        // SAFETY: see above.
        unsafe {
            slot.draw(device, refresh, |theatre| {
                theatre.draw(journey, [width, height], refresh)
            })
        }
    })
}
