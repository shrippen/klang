//! Undoing a put on: the queue it replaced comes back, for a short while.
//!
//! ```text
//!   A plays, put on B  ──▶  B plays, A waits as the one undo (its song, its second)
//!   undo               ──▶  A plays on where it was, B is gone (not laid aside)
//!   30 s, put on, take up or a scene  ──▶  no undo
//! ```
//! Kept apart from the queues laid aside: also a queue only looked into can come back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::begun::What;
use super::{Core, Kept, Pause};
use crate::Start;

/// How long after the put on it can be undone.
const WITHIN: Duration = Duration::from_secs(30);

/// A queue a put on replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct Undo {
    pub(super) kept: Kept,
    /// The source its song sounds under, until that is cut off (as `Begun`'s).
    pub(super) source: Option<String>,
}

impl Undo {
    /// What would come back, for its name.
    pub fn what(&self) -> What<'_> {
        self.kept.what()
    }
}

impl Core {
    /// A put on replaced `replaced` at `now`: only what the person played can come back.
    pub(super) fn replaced_by_put_on(
        &mut self,
        replaced: Kept,
        source: Option<String>,
        now: Instant,
    ) {
        let kept = replaced.begun(0.0).then_some(replaced);
        self.aside.undo = kept.map(|kept| (Arc::new(Undo { kept, source }), now));
    }

    /// What an undo would bring back at `now`.
    pub(crate) fn undoable(&self, now: Instant) -> Option<Arc<Undo>> {
        let (undo, at) = self.aside.undo.as_ref()?;
        (now.saturating_duration_since(*at) < WITHIN).then(|| undo.clone())
    }

    /// The queue replaced plays on where it was, also out of a pause; the one that replaced
    /// it is dropped.
    pub(super) fn undo(&mut self, now: Instant) {
        let Some(undo) = self.undoable(now) else {
            return;
        };
        self.aside.undo = None;
        // It may lie under Weiterhören too: it plays now.
        self.aside.drop_same(&undo.kept);
        let kept = self.again(undo.kept.clone(), undo.source.as_ref());
        self.bring_back(kept);
        if let Some(key) = self.queue.playing() {
            self.call(key, Start::Cut, Pause::End);
        }
    }
}
