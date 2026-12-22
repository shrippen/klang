//! Which player a core opens, and where a test run keeps its files.

use klang_player::{Muse, Player};

use super::Core;

impl Core {
    /// The servers' player; a test run keeps its cache and history beside its settings.
    pub(super) fn open_servers(&self, muse: Muse) -> Result<Player, klang_player::Error> {
        #[cfg(test)]
        {
            let cache = self.settings_file.with_file_name("cache");
            let history = cache.join("history.yaml");
            Player::open_in(self.settings.clone(), muse, cache, history)
        }
        #[cfg(not(test))]
        Player::open(self.settings.clone(), muse)
    }

    /// The demo's player; a test run keeps its files beside its settings, not in the real cache.
    #[cfg(feature = "demo")]
    pub(super) fn open_demo(&self) -> Result<Player, klang_player::Error> {
        #[cfg(test)]
        return Player::demo_in(&self.settings, &self.settings_file.with_file_name("demo"));
        #[cfg(not(test))]
        Player::demo(&self.settings)
    }
}
