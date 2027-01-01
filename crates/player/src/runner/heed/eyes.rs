//! What watches the listener's head: the webcam's tracker, or in the demo a made-up one.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};

use klang_dsp::Head;
use klang_engine::Listener;
use klang_head::{Glance, Source, Tracker, Turn};

use crate::HeadState;

/// A source that is on; it goes off when this is dropped.
pub(crate) trait Watching: Send {
    fn state(&self) -> HeadState;
    fn cameras(&self) -> Vec<String>;
    /// The name of the camera at work; none until it is open.
    fn camera(&self) -> Option<String>;
    /// None: the front is where the head looks calmly next.
    fn set_front(&self, front: Option<Turn>);
    fn front(&self) -> Option<Turn>;
    /// The looks since the last call.
    fn looks(&mut self) -> Vec<Glance>;
}

/// What is told the head about thirty times a second.
pub(crate) type Told = Box<dyn Fn(Head) + Send>;

/// Switches a source on: the camera by its name, none any.
pub(crate) type Cameras =
    Arc<dyn Fn(Source, Option<String>, Told) -> Box<dyn Watching> + Send + Sync>;

struct Filmed {
    tracker: Tracker,
    looks: Receiver<Glance>,
}

impl Watching for Filmed {
    fn state(&self) -> HeadState {
        self.tracker.state()
    }

    fn cameras(&self) -> Vec<String> {
        self.tracker.cameras()
    }

    fn camera(&self) -> Option<String> {
        self.tracker.camera()
    }

    fn set_front(&self, front: Option<Turn>) {
        self.tracker.set_front(front);
    }

    fn front(&self) -> Option<Turn> {
        self.tracker.front()
    }

    fn looks(&mut self) -> Vec<Glance> {
        self.looks.try_iter().collect()
    }
}

/// The webcams of this computer.
pub(crate) fn cameras() -> Cameras {
    Arc::new(|source, camera, told| {
        let tracker = Tracker::start(source, camera, None, told);
        let looks = tracker.looks();
        Box::new(Filmed { tracker, looks })
    })
}

/// A head that looks ahead, for the demo: no camera is opened.
#[cfg(any(test, feature = "demo"))]
pub(crate) fn made_up() -> Cameras {
    struct Made;

    const NAME: &str = "Demo camera";

    impl Watching for Made {
        fn state(&self) -> HeadState {
            HeadState::Seen(Head::default())
        }
        fn cameras(&self) -> Vec<String> {
            vec![NAME.into()]
        }
        fn camera(&self) -> Option<String> {
            Some(NAME.into())
        }
        fn set_front(&self, _: Option<Turn>) {}
        fn front(&self) -> Option<Turn> {
            None
        }
        fn looks(&mut self) -> Vec<Glance> {
            vec![Glance {
                taken: 0.0,
                done: 0.0,
                camera: Some(Head::default()),
                measured: Some(Head::default()),
                sure: 1.0,
                toward: [0.0, 1.0, 0.0],
                heard: Head::default(),
                format: Default::default(),
            }]
        }
    }

    Arc::new(|_, _, told| {
        told(Head::default());
        Box::new(Made)
    })
}

/// The head as the music gets it: written by the source's thread, read by whoever draws it,
/// and passed to the engine while the music is held in the room.
#[derive(Clone, Default)]
pub(crate) struct Turned(Arc<Mutex<Ears>>);

#[derive(Default)]
struct Ears {
    /// The music is held in the room.
    held: bool,
    /// None while nothing watches.
    head: Option<Head>,
}

impl Turned {
    pub(crate) fn now(&self) -> Option<Head> {
        self.ears().head
    }

    pub(super) fn tell(&self, listener: &Listener, head: Head) {
        let mut ears = self.ears();
        ears.head = Some(head);
        if ears.held {
            listener.turn(Some(head));
        }
    }

    /// Holds the music in the room, facing ahead at first, or lets it be flat again.
    pub(super) fn hold(&self, listener: &Listener, held: bool) {
        let mut ears = self.ears();
        if ears.held == held {
            return;
        }
        ears.held = held;
        listener.turn(held.then(Head::default));
    }

    /// Nothing watches any more: the music faces ahead.
    pub(super) fn unwatched(&self, listener: &Listener) {
        let mut ears = self.ears();
        ears.head = None;
        if ears.held {
            listener.turn(Some(Head::default()));
        }
    }

    pub(super) fn held(&self) -> bool {
        self.ears().held
    }

    fn ears(&self) -> std::sync::MutexGuard<'_, Ears> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
