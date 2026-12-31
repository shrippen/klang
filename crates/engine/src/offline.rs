//! The engine without a device: the mixer renders when asked, as fast as it can, and the
//! decks decode inline. Same commands, events and status as the render thread, the same
//! result on every run: what tests listen to.

use std::sync::{Arc, Mutex};

use crossbeam_channel::{Receiver, Sender};
use klang_dsp::Levels;

use crate::Command;
use crate::Status;
use crate::mix::{BLOCK, Mixer};

pub(crate) struct Offline {
    pub(crate) mixer: Mixer,
    pub(crate) commands: Receiver<Command>,
    pub(crate) levels: Sender<Levels>,
    pub(crate) status: Arc<Mutex<Status>>,
    /// Frames from the mixer to the ear, as a ring and a device would hold them.
    #[cfg(test)]
    pub(crate) latency: usize,
    #[cfg(test)]
    pub(crate) card: Option<Card>,
}

/// A card for tests: no drain to wait for, it changes its rate between two blocks.
#[cfg(test)]
pub(crate) struct Card {
    /// Whether it opens at a rate.
    pub(crate) opens: fn(u32) -> bool,
    pub(crate) switched: Vec<(usize, u32)>,
}

impl Offline {
    /// At least `frames` frames (whole blocks) in the output layout. Commands sent before
    /// take effect at the next block, as on the render thread; levels go out at once.
    pub(crate) fn render(&mut self, frames: usize) -> Vec<f32> {
        let channels = self.mixer.channels();
        let blocks = frames.div_ceil(BLOCK);
        let mut out = Vec::with_capacity(blocks * BLOCK * channels);

        for _ in 0..blocks {
            while let Ok(command) = self.commands.try_recv() {
                // Quit only matters to a thread; an offline engine ends when dropped.
                let _ = self.mixer.handle(command);
            }
            #[cfg(test)]
            self.tune(out.len() / channels);
            if self.mixer.silent() {
                out.resize(out.len() + BLOCK * channels, 0.0);
                self.mixer.stand(BLOCK);
                continue;
            }
            let levels = &self.levels;
            let block = self.mixer.render(|measured| {
                let _ = levels.try_send(measured);
            });
            out.extend_from_slice(block);
        }

        #[cfg(test)]
        let unheard = self.latency;
        #[cfg(not(test))]
        let unheard = 0;
        if let Ok(mut status) = self.status.lock() {
            self.mixer.publish(&mut status, unheard);
        }
        out
    }

    /// Does what the render thread does with a wish for another rate.
    #[cfg(test)]
    fn tune(&mut self, frame: usize) {
        let Some(card) = self.card.as_mut() else {
            return;
        };
        let Some(rate) = self.mixer.wish() else {
            return;
        };
        if !(card.opens)(rate) {
            self.mixer.refuse(rate);
            return;
        }
        card.switched.push((frame, rate));
        self.mixer.retune(rate, self.mixer.layout());
    }
}
