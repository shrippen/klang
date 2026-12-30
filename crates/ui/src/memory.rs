//! Where the window keeps what it remembers (QML's `Settings`): one file beside the
//! player's `settings.yaml`, the demo's its own.

use std::ffi::OsString;
use std::fs::{OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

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

/// Only the owner reads and writes it.
const OWNER_ONLY: u32 = 0o600;

/// Makes `file`, or what it links to, readable by its owner alone before Qt touches it: Qt
/// would make it for everyone, and keeps the rights a file has. klang starts either way.
fn keep_private(file: &Path) {
    if let Err(why) = owner_only(file) {
        log::warn!("{}: others may read it: {why}", file.display());
    }
}

/// Creates a missing `file`; what is in it stays.
fn owner_only(file: &Path) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }

    let mut open = OpenOptions::new();
    let handle = open.append(true).create(true).mode(OWNER_ONLY).open(file)?;
    handle.set_permissions(Permissions::from_mode(OWNER_ONLY))
}

#[cfg(not(test))]
fn config_home() -> Option<OsString> {
    std::env::var_os(CONFIG_HOME)
}

/// A test that builds a window must not touch the person's file: a folder of this run.
#[cfg(test)]
fn config_home() -> Option<OsString> {
    let name = format!("klang-ui-test-{}", std::process::id());
    Some(std::env::temp_dir().join(name).into())
}

/// `file` for this process's environment, its owner's alone: what QML is told to write.
pub(crate) fn own(world: World) -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    let file = file(world, config_home(), home);
    keep_private(&file);
    file
}
