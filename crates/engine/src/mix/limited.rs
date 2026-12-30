//! Whether the limiter altered the song now led, held until another song or a jump: told
//! per block it would flicker on a loud song.
//!
//! ```text
//!  new lead ─▶ │◀─ still the old one's frames: up to the new one's start ─▶│ counted ─▶
//!              │   in the block, and the latency behind it                  │
//! ```

use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use klang_dsp::limiter::Limiting;

#[derive(Debug, Default)]
pub(super) struct Limited {
    /// The lead's id, hashed: keeping the text would allocate while rendering.
    lead: Option<u64>,
    hit: bool,
    /// Frames still to leave the chain that went in before the lead or the jump.
    stale: usize,
}

impl Limited {
    pub(super) fn hit(&self) -> bool {
        self.hit
    }

    /// The limiter is off and nothing is heard of it any more.
    pub(super) fn forget(&mut self) {
        self.hit = false;
    }

    /// Another song or second goes into the chain: the next `stale` frames out of it are
    /// still of what went in before.
    pub(super) fn anew(&mut self, stale: usize) {
        self.hit = false;
        self.stale = stale;
    }

    /// A rendered block of `frames`, `limiting` what the limiter did to it. `ahead` counts
    /// the frames from the block's start on that a new `lead` has no part in. Switched off,
    /// the limiter is no reason any more.
    pub(super) fn block(
        &mut self,
        lead: Option<&str>,
        limiting: Limiting,
        frames: usize,
        ahead: usize,
    ) {
        let lead = lead.map(|id| BuildHasherDefault::<DefaultHasher>::default().hash_one(id));
        if lead.is_some() && self.lead != lead {
            self.lead = lead;
            self.anew(ahead);
        }
        match limiting {
            Limiting::Off => self.hit = false,
            Limiting::Kept => {}
            Limiting::Altered(at) => self.hit |= at >= self.stale,
        }
        self.stale = self.stale.saturating_sub(frames);
    }
}
