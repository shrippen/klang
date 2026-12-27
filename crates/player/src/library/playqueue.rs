//! The queue the server keeps for all the person's devices.

use klang_navidrome::PlayQueue;

use super::{Error, Library};

impl Library {
    /// The queue saved there, if one is.
    pub(crate) fn server_queue(&self) -> Result<Option<PlayQueue>, Error> {
        self.source()?.play_queue()
    }

    /// Saves `song_ids` there, standing at `current`, as `device`.
    pub(crate) fn save_server_queue(
        &self,
        song_ids: &[String],
        current: Option<&str>,
        position_s: f64,
        device: &str,
    ) -> Result<(), Error> {
        self.source()?
            .save_play_queue(song_ids, current, position_s, device)
    }
}
