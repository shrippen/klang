//! The queue the server keeps for all the person's devices.

use klang_navidrome::PlayQueue;

use super::{Error, Library};

impl Library {
    /// The queue saved there, if one is. Without a usable server there is none: the
    /// connection check says what is wrong with it.
    pub(crate) fn server_queue(&self) -> Result<Option<PlayQueue>, Error> {
        let Ok(source) = self.source() else {
            return Ok(None);
        };
        source.play_queue()
    }

    /// Saves `song_ids` there, standing at `current`, as `device`.
    pub(crate) fn save_server_queue(
        &self,
        song_ids: &[String],
        current: Option<&str>,
        position_s: f64,
        device: &str,
    ) -> Result<(), Error> {
        let Ok(source) = self.source() else {
            return Ok(());
        };
        source.save_play_queue(song_ids, current, position_s, device)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    /// Without a server there is no queue on it: nothing to warn of.
    #[test]
    fn without_a_server_no_queue_is_kept_there() {
        let dir = tempfile::tempdir().unwrap();
        let history = dir.path().join("history.yaml");
        let library = Library::open(&Settings::default(), dir.path(), history).unwrap();

        assert_eq!(library.server_queue(), Ok(None));
        assert_eq!(library.save_server_queue(&[], None, 0.0, "here"), Ok(()));
    }
}
