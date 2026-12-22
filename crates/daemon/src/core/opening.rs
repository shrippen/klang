//! Which player a core opens, and where a test run keeps its files.

use klang_player::{Muse, Player};

use super::Core;

impl Core {
    /// The servers' player; a test run keeps its cache and history beside its settings.
    pub(super) fn open_servers(&self, muse: Muse) -> Result<Player, klang_player::Error> {
        #[cfg(any(test, feature = "testing"))]
        {
            let cache = self.settings_file.with_file_name("cache");
            let history = cache.join("history.yaml");
            Player::open_in(self.settings.clone(), muse, cache, history)
        }
        #[cfg(not(any(test, feature = "testing")))]
        Player::open(self.settings.clone(), muse)
    }

    /// The demo's player; a test run keeps its files beside its settings, not in the real cache.
    #[cfg(feature = "demo")]
    pub(super) fn open_demo(&self) -> Result<Player, klang_player::Error> {
        #[cfg(any(test, feature = "testing"))]
        return Player::demo_in(&self.settings, &self.settings_file.with_file_name("demo"));
        #[cfg(not(any(test, feature = "testing")))]
        Player::demo(&self.settings)
    }
}

/// Which library a test's core has.
#[cfg(any(test, feature = "testing"))]
pub enum Scratch {
    /// The servers, none set up: settings are saved, nothing plays.
    Servers,
    /// The made-up library, into the silent device.
    #[cfg(feature = "demo")]
    Demo,
}

#[cfg(any(test, feature = "testing"))]
impl Core {
    /// A core for a test of the wire: its files in `dir`, the queue kept there, secrets in
    /// memory, on no bus.
    pub(crate) fn scratch(dir: &std::path::Path, library: Scratch) -> Core {
        let settings = dir.join("settings.yaml");
        let mut core = Core::at(settings, klang_player::KeyStore::Memory);
        core.queue_file = Some(dir.join("queue.yaml"));
        core.origin = match library {
            Scratch::Servers => super::Origin::Servers,
            #[cfg(feature = "demo")]
            Scratch::Demo => super::Origin::Demo,
        };
        core
    }
}
