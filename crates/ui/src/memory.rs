//! Where the window keeps what it remembers (QML's `Settings`): one file beside the
//! player's `settings.yaml`, the demo's its own.

use std::ffi::OsString;
use std::path::PathBuf;

use klang_wire::World;

#[cfg(test)]
mod tests;

const CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const FILE: &str = "window.conf";
const DEMO_FILE: &str = "window-demo.conf";

/// The window's file for `world`, with `XDG_CONFIG_HOME` as `set` and `HOME` as `home`.
/// The player's rule for its folder: an empty or relative `set` is not set.
pub(crate) fn file(world: World, set: Option<OsString>, home: OsString) -> PathBuf {
    let base = set
        .map(PathBuf::from)
        .filter(|set| set.is_absolute())
        .unwrap_or_else(|| PathBuf::from(home).join(".config"));
    let name = match world {
        World::Person => FILE,
        World::Demo => DEMO_FILE,
    };
    base.join("klang").join(name)
}

/// `file` for this process's environment.
pub(crate) fn own(world: World) -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    file(world, std::env::var_os(CONFIG_HOME), home)
}
