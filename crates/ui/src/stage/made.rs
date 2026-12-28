//! An engine on each device of Qt's: made on a thread of its own, made again where the card
//! was lost, and kept in a slot of the render thread.
//!
//! ```text
//!  Making ──► Ready ──(card lost)──► Making, or Never where it did not live long
//!     └─────► Never
//!
//!  `prepare` on a thread of its own ──Parts──► `finish` on the render thread
//! ```

use std::cell::{Cell, RefCell};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use klang_buehne::gpu::{Gpu, Handles};
use klang_buehne::vk::{self, Handle};
use klang_buehne::wgpu;

use super::{Device, Drawn};

/// An engine whose card was lost sooner than this after it was made is not made again.
pub(super) const LIVES: Duration = Duration::from_secs(30);
/// Until the next look whether the engine is made.
const MAKING_MS: u32 = 50;

/// What draws on Qt's device.
pub(super) trait Engine: Sized + 'static {
    /// For the log, where there is none.
    const NAME: &str;

    /// What the other thread hands back.
    type Parts: Send + 'static;

    /// May take long: called on a thread of its own.
    fn prepare(gpu: Gpu, refresh: f32) -> Result<Self::Parts, String>;

    /// Called on the render thread: what must not move between threads is made here.
    fn finish(parts: Self::Parts) -> Result<Self, String>;

    /// The card is lost to it.
    fn lost(&self) -> bool;

    /// One item's picture is gone, `key` its item's.
    fn forget_item(&mut self, _key: u64) {}

    /// Nobody shows a picture of it: its buffers go.
    fn release(&mut self);
}

/// The engine for one device of Qt's.
pub(super) enum Made<E: Engine> {
    Making(Making<E>),
    Ready(Box<Ready<E>>),
    /// The engine cannot use this device.
    Never(u64),
}

pub(super) struct Ready<E> {
    device: u64,
    pub(super) made: Instant,
    pub(super) engine: E,
}

/// The engine is being made on a thread of its own: Qt's window waits for this one.
pub(super) struct Making<E: Engine> {
    device: u64,
    thread: Option<JoinHandle<Result<E::Parts, String>>>,
    /// The last one to go: wgpu then waits for the queue, which Qt's thread, this one, uses
    /// too. Else it would go on the other thread where making the engine fails.
    _queue: wgpu::Queue,
}

impl<E: Engine> Drop for Making<E> {
    /// Qt's device must outlive what is made on it.
    fn drop(&mut self) {
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

impl<E: Engine> Made<E> {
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
            Ok(gpu) => Self::make(device, gpu, move |gpu| E::prepare(gpu, refresh)),
            Err(why) => Self::never(device, &why),
        }
    }

    pub(super) fn make(
        device: u64,
        gpu: Gpu,
        parts: impl FnOnce(Gpu) -> Result<E::Parts, String> + Send + 'static,
    ) -> Self {
        let queue = gpu.queue.clone();
        let thread = std::thread::Builder::new()
            .name("klang-stage".into())
            .spawn(move || parts(gpu));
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
        log::error!("no {}: {why}", E::NAME);
        Self::Never(device)
    }

    /// The engine for `device`, made by `begin` where there is none yet, or where the card
    /// was lost to the one there was.
    pub(super) fn of(
        slot: &mut Option<Self>,
        device: u64,
        begin: impl FnOnce() -> Self,
    ) -> &mut Self {
        let lost = match slot {
            Some(Self::Ready(ready)) if ready.device == device && ready.engine.lost() => {
                Some(ready.made.elapsed())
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
            Self::Ready(ready) => ready.device,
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
                Ok(parts) => match parts.and_then(E::finish) {
                    Ok(engine) => Self::Ready(Box::new(Ready {
                        device,
                        made: Instant::now(),
                        engine,
                    })),
                    Err(why) => Self::never(device, &why),
                },
                Err(_) => Self::never(device, "making it panicked"),
            };
        }
        self
    }
}

/// The place of one kind of engine on a thread, one for each of Qt's devices: with the
/// "basic" render loop, two windows are two devices on one thread. Kept when the items go,
/// so that opening a mode again builds no pipelines.
pub(super) struct Slot<E: Engine> {
    made: RefCell<Vec<Option<Made<E>>>>,
    /// Items' pictures on screen.
    shown: Cell<u32>,
}

impl<E: Engine> Slot<E> {
    pub(super) const fn new() -> Self {
        Self {
            made: RefCell::new(Vec::new()),
            shown: Cell::new(0),
        }
    }

    /// Whether an engine is there or being made.
    pub(super) fn begun(&self) -> bool {
        !self.made.borrow().is_empty()
    }

    pub(super) fn claim(&self) {
        self.shown.set(self.shown.get() + 1);
    }

    /// A picture on `device` is gone; with the last one the engines give their buffers back.
    pub(super) fn release(&self, device: u64, key: u64) {
        self.shown.set(self.shown.get().saturating_sub(1));
        let last = self.shown.get() == 0;
        for made in self.made.borrow_mut().iter_mut() {
            let Some(Made::Ready(ready)) = made else {
                continue;
            };
            // the item may have a new picture on another device by now
            if ready.device == device {
                ready.engine.forget_item(key);
            }
            if last {
                ready.engine.release();
            }
        }
    }

    /// Qt's `device` is about to go: its engine goes before it.
    pub(super) fn forget(&self, device: u64) {
        self.made
            .borrow_mut()
            .retain(|made| made.as_ref().map(Made::device) != Some(device));
    }

    /// Lets the engine for Qt's device draw, once it is made.
    ///
    /// # Safety
    /// `device` is Qt's on this, its render thread.
    pub(super) unsafe fn draw(
        &self,
        device: &Device,
        refresh: f32,
        draw: impl FnOnce(&mut E) -> Drawn,
    ) -> Drawn {
        let mut all = self.made.borrow_mut();
        let ours = |made: &Option<Made<E>>| made.as_ref().map(Made::device) == Some(device.device);
        let index = all.iter().position(ours).unwrap_or_else(|| {
            all.push(None);
            all.len() - 1
        });
        // SAFETY: see above.
        let begin = || unsafe { Made::begin(device, refresh) };
        match Made::of(&mut all[index], device.device, begin) {
            Made::Ready(ready) => draw(&mut ready.engine),
            Made::Making(_) => Drawn {
                wait_ms: MAKING_MS,
                moving: true,
                ..Default::default()
            },
            Made::Never(_) => Drawn {
                failed: true,
                ..Default::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes which items' pictures it was told to forget.
    #[derive(Default)]
    struct Fake(Vec<u64>);

    impl Engine for Fake {
        const NAME: &str = "fake";
        type Parts = ();

        fn prepare(_: Gpu, _: f32) -> Result<(), String> {
            Ok(())
        }

        fn finish((): ()) -> Result<Self, String> {
            Ok(Self::default())
        }

        fn lost(&self) -> bool {
            false
        }

        fn forget_item(&mut self, key: u64) {
            self.0.push(key);
        }

        fn release(&mut self) {}
    }

    /// With the "basic" render loop an item's old node may go after it was shown in another
    /// window, on another device, of the same thread.
    #[test]
    fn a_picture_goes_only_from_its_own_device() {
        let slot: Slot<Fake> = Slot::new();
        for device in [1, 2] {
            slot.made
                .borrow_mut()
                .push(Some(Made::Ready(Box::new(Ready {
                    device,
                    made: Instant::now(),
                    engine: Fake::default(),
                }))));
            slot.claim();
        }
        slot.release(1, 7);
        let forgot: Vec<usize> = slot
            .made
            .borrow()
            .iter()
            .map(|made| match made {
                Some(Made::Ready(ready)) => ready.engine.0.len(),
                _ => 0,
            })
            .collect();
        assert_eq!(forgot, [1, 0]);
    }
}
