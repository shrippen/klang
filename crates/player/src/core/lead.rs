//! The song leading the scene, and what stands for it until the engine plays it: a card
//! that follows each song's rate begins it a moment late.

use klang_navidrome::Song;

use super::Core;

/// The song leading the scene.
pub(super) struct Lead {
    pub(super) id: String,
    pub(super) song: Song,
    /// Its entry in the queue.
    pub(super) key: Option<u32>,
    /// Where it is now (not the furthest second heard).
    pub(super) position_s: f64,
    pub(super) onset: Onset,
}

/// How far the lead is from sounding.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Onset {
    /// Placed from silence: nothing is named before the engine says it began.
    Awaited,
    /// Placed over a song that was on.
    Replaces,
    /// What followed the song that ended: it leads already.
    Follows,
    /// The engine said it began.
    Begun,
}

impl Onset {
    /// Whether it is shown as the song playing.
    pub(super) fn on(self) -> bool {
        self != Onset::Awaited
    }
}

impl Core {
    /// Where the lead stands while the engine follows no source of it (not begun yet, or
    /// just ended), and how long it is.
    pub(crate) fn unheard(&self, followed: Option<&str>) -> Option<(f64, Option<f64>)> {
        let lead = self.lead.as_ref()?;
        if followed == Some(lead.id.as_str()) {
            return None;
        }
        let length = (lead.song.duration_s > 0).then(|| f64::from(lead.song.duration_s));
        Some((lead.position_s, length))
    }

    /// Where a lead that is shown but has not begun yet will start.
    pub(super) fn unbegun_s(&self) -> Option<f64> {
        let lead = self.lead.as_ref()?;
        let unbegun = lead.onset.on() && lead.onset != Onset::Begun;
        unbegun.then_some(lead.position_s)
    }

    /// A seek before the lead has begun: it starts there, and only from there is it heard.
    pub(super) fn sought(&mut self, seconds: f64) {
        let Some(lead) = self.lead.as_mut().filter(|lead| lead.onset != Onset::Begun) else {
            return;
        };
        lead.position_s = seconds.max(0.0);
        self.begun.insert(lead.id.clone(), lead.position_s);
    }
}
