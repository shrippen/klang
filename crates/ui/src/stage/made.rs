//! An engine on one device of Qt's: made on a thread of its own, made again where the card
//! was lost, and kept in a slot of the render thread.
//!
//! ```text
//!  Making ──► Ready ──(card lost)──► Making, or Never where it did not live long
//!     └─────► Never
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
pub(super) trait Engine: Sized + Send + 'static {
    /// For the log, where there is none.
    const NAME: &str;

    /// May take long: called on a thread of its own.
    fn new(gpu: Gpu, refresh: f32) -> Result<Self, String>;

    /// The card is lost to it.
    fn lost(&self) -> bool;

    /// Nobody shows its picture: its buffers go.
    fn release(&mut self);
}

/// The engine for one device of Qt's.
pub(super) enum Made<E> {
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
pub(super) struct Making<E> {
    device: u64,
    thread: Option<JoinHandle<Result<(Instant, E), String>>>,
    /// The last one to go: wgpu then waits for the queue, which Qt's thread, this one, uses
    /// too. Else it would go on the other thread where making the engine fails.
    _queue: wgpu::Queue,
}

impl<E> Drop for Making<E> {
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
            Ok(gpu) => Self::make(device, gpu, move |gpu| E::new(gpu, refresh)),
            Err(why) => Self::never(device, &why),
        }
    }

    pub(super) fn make(
        device: u64,
        gpu: Gpu,
        engine: impl FnOnce(Gpu) -> Result<E, String> + Send + 'static,
    ) -> Self {
        let queue = gpu.queue.clone();
        let thread = std::thread::Builder::new()
            .name("klang-stage".into())
            .spawn(move || engine(gpu).map(|engine| (Instant::now(), engine)));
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
                Ok(Ok((made, engine))) => Self::Ready(Box::new(Ready {
                    device,
                    made,
                    engine,
                })),
                Ok(Err(why)) => Self::never(device, &why),
                Err(_) => Self::never(device, "making it panicked"),
            };
        }
        self
    }
}

/// The place of one kind of engine on the render thread. Kept when the items go, so that
/// opening a mode again builds no pipelines.
pub(super) struct Slot<E> {
    made: RefCell<Option<Made<E>>>,
    /// Items' pictures on screen.
    shown: Cell<u32>,
}

impl<E: Engine> Slot<E> {
    pub(super) const fn new() -> Self {
        Self {
            made: RefCell::new(None),
            shown: Cell::new(0),
        }
    }

    pub(super) fn claim(&self) {
        self.shown.set(self.shown.get() + 1);
    }

    /// A picture is gone; with the last one the engine gives its buffers back.
    pub(super) fn release(&self) {
        self.shown.set(self.shown.get().saturating_sub(1));
        if self.shown.get() > 0 {
            return;
        }
        if let Some(Made::Ready(ready)) = self.made.borrow_mut().as_mut() {
            ready.engine.release();
        }
    }

    /// Qt's device is about to go: the engine goes before it.
    pub(super) fn forget(&self) {
        *self.made.borrow_mut() = None;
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
        let mut slot = self.made.borrow_mut();
        // SAFETY: see above.
        let begin = || unsafe { Made::begin(device, refresh) };
        match Made::of(&mut slot, device.device, begin) {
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
