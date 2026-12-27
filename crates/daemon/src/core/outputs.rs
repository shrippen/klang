//! The sound cards to choose an output from.

use super::{Brought, Core, Kind};

impl Core {
    /// The outputs of this computer. Listing them probes each one, which can be slow.
    pub(crate) fn load_outputs(&mut self) -> i32 {
        self.spawn_now(Kind::Outputs, || {
            Ok(Brought::outputs(klang_player::devices()))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use klang_player::KeyStore;

    use super::super::{Core, Update};

    /// The list is there to choose a device when none opens: it waits for no player.
    #[test]
    fn the_outputs_are_listed_without_a_player() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
        let id = core.load_outputs();

        let asked = Instant::now();
        let mut reported = false;
        while !reported && asked.elapsed() < Duration::from_secs(30) {
            reported = core
                .poll()
                .iter()
                .any(|u| matches!(u, Update::Loaded { id: told, .. } if *told == id));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(reported);
    }
}
