//! Which player a core opens, and where a test run keeps its files.

use std::path::PathBuf;

use klang_player::{Muse, Player, Settings, cache_dir};

use super::{Core, Origin};

/// The output that plays to nowhere.
pub(super) const SILENT_DEVICE: &str = "alsa:null";
/// The demo's cache folder, beside klang's own, as `Player::demo` has it.
#[cfg(feature = "demo")]
const DEMO_CACHE: &str = "klang-demo";

/// Whose sound card and folders a core uses. A core is a test's unless `Core::new` made it:
/// how the program was built decides nothing.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Whose {
    Person,
    /// Silent, its files beside its settings.
    Test,
}

impl Core {
    /// Where klangd keeps files of its own; a test's beside its settings.
    pub(super) fn cache_dir(&self) -> PathBuf {
        if self.whose == Whose::Test {
            return self.settings_file.with_file_name("cache");
        }
        match self.origin {
            Origin::Servers => cache_dir(),
            #[cfg(feature = "demo")]
            Origin::Demo => cache_dir().with_file_name(DEMO_CACHE),
        }
    }

    /// A test's core plays into the silent device, whatever the test says: never on the
    /// machine's sound card.
    pub(super) fn silence(&self) {
        if self.whose == Whose::Person {
            return;
        }
        self.settings.set(self.silenced(self.settings.get()));
    }

    /// `settings` with the silent device, for a test's core.
    pub(super) fn silenced(&self, mut settings: Settings) -> Settings {
        if self.whose == Whose::Test {
            settings.output.device = Some(SILENT_DEVICE.to_string());
        }
        settings
    }

    /// The servers' player; a test's keeps its cache and history beside its settings.
    pub(super) fn open_servers(&self, muse: Muse) -> Result<Player, klang_player::Error> {
        if self.whose == Whose::Person {
            return Player::open(self.settings.clone(), muse);
        }
        let cache = self.settings_file.with_file_name("cache");
        let history = cache.join("history.yaml");
        Player::open_in(self.settings.clone(), muse, cache, history)
    }

    /// The demo's player; a test's keeps its files beside its settings, not in the real cache.
    #[cfg(feature = "demo")]
    pub(super) fn open_demo(&self) -> Result<Player, klang_player::Error> {
        if self.whose == Whose::Person {
            return Player::demo(&self.settings);
        }
        Player::demo_in(&self.settings, &self.settings_file.with_file_name("demo"))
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

#[cfg(test)]
mod tests;
