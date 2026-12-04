//! The one seam to the system's key store: passwords and tokens live there, never in a
//! file. Each secret is filed under the settings file it belongs to, so a second settings
//! file (a test's, say) never touches the first one's secrets.
//!
//! ```text
//!  Settings::load/save ─▶ secrets::read/keep(Secret, file) ─▶ key store (Secret Service)
//! ```
//! In this crate's tests, and after `keep_secrets_in_memory` (which only tests of other
//! crates call), the key store is a map in memory: tests never reach the person's.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set by a test of another crate: secrets go to a map in memory from then on.
static IN_MEMORY: AtomicBool = AtomicBool::new(false);

/// For tests of crates that use the player (the app's): from now on this process keeps
/// secrets in memory, never in the person's key store. No program calls it.
pub fn keep_secrets_in_memory() {
    IN_MEMORY.store(true, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Secret {
    NavidromePassword,
    AudioMuseToken,
}

impl Secret {
    fn name(self) -> &'static str {
        match self {
            Secret::NavidromePassword => "navidrome-password",
            Secret::AudioMuseToken => "audiomuse-token",
        }
    }
}

/// The key under which `secret` of the settings in `file` is kept: by the file's real
/// path, so a link to it or a relative path finds the same secret. Before the file
/// exists its folder is resolved and the name kept: the same key once it is written.
fn key(secret: Secret, file: &Path) -> String {
    let in_folder = || {
        let dir = std::fs::canonicalize(file.parent()?).ok()?;
        Some(dir.join(file.file_name()?))
    };
    let file = std::fs::canonicalize(file)
        .ok()
        .or_else(in_folder)
        .unwrap_or_else(|| file.to_path_buf());
    format!("{} {}", secret.name(), file.display())
}

/// `secret` of the settings in `file`; empty when none is kept. An error when the store
/// cannot be read (none running, locked): an empty secret then would be wrong, and the
/// next save would remove the kept one.
pub(crate) fn read(secret: Secret, file: &Path) -> Result<String, String> {
    store::read(&key(secret, file)).map_err(|why| format!("key store: {why}"))
}

/// Keeps `value` as `secret` of the settings in `file`; an empty value removes it.
/// Removing what is not there, or with the store closed, is no error.
pub(crate) fn keep(secret: Secret, file: &Path, value: &str) -> Result<(), String> {
    let key = key(secret, file);
    if value.is_empty() {
        store::remove(&key);
        return Ok(());
    }
    store::write(&key, value).map_err(|why| format!("key store: {why}"))
}

/// The key store this process uses: the system's, or in tests the map in memory.
mod store {
    use super::{IN_MEMORY, Ordering, memory, system};

    fn in_memory() -> bool {
        cfg!(test) || IN_MEMORY.load(Ordering::Relaxed)
    }

    pub(super) fn read(key: &str) -> Result<String, String> {
        match in_memory() {
            true => memory::read(key),
            false => system::read(key),
        }
    }

    pub(super) fn write(key: &str, value: &str) -> Result<(), String> {
        match in_memory() {
            true => memory::write(key, value),
            false => system::write(key, value),
        }
    }

    pub(super) fn remove(key: &str) {
        match in_memory() {
            true => memory::remove(key),
            false => system::remove(key),
        }
    }
}

/// The system's key store.
mod system {
    /// The service every klang secret is filed under.
    const SERVICE: &str = "klang";

    fn entry(key: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, key).map_err(|e| e.to_string())
    }

    pub(super) fn read(key: &str) -> Result<String, String> {
        match entry(key)?.get_password() {
            Ok(value) => Ok(value),
            Err(keyring::Error::NoEntry) => Ok(String::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub(super) fn write(key: &str, value: &str) -> Result<(), String> {
        entry(key)?.set_password(value).map_err(|e| e.to_string())
    }

    pub(super) fn remove(key: &str) {
        if let Ok(entry) = entry(key) {
            let _ = entry.delete_credential();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_the_file_finds_the_same_secret() {
        let dir = std::env::temp_dir().join(format!("klang-secret-link-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.yaml");
        let link = dir.join("link.yaml");
        std::fs::write(&file, "{}").unwrap();
        let _ = std::os::unix::fs::symlink(&file, &link);

        keep(Secret::NavidromePassword, &file, "hunter2").unwrap();
        let found = read(Secret::NavidromePassword, &link).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(found, "hunter2");
    }

    #[test]
    fn a_secret_kept_before_the_file_exists_is_found_after() {
        let base = std::env::temp_dir().join(format!("klang-secret-new-{}", std::process::id()));
        let real = base.join("real");
        let linked = base.join("linked");
        std::fs::create_dir_all(&real).unwrap();
        let _ = std::os::unix::fs::symlink(&real, &linked);
        let file = linked.join("settings.yaml");

        keep(Secret::NavidromePassword, &file, "hunter2").unwrap();
        std::fs::write(&file, "{}").unwrap();
        let found = read(Secret::NavidromePassword, &file).unwrap();
        let _ = std::fs::remove_dir_all(base);
        assert_eq!(found, "hunter2");
    }
}

/// A map in memory, per thread, standing in for the key store in tests.
pub(crate) mod memory {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static KEPT: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
        static CLOSED: RefCell<bool> = const { RefCell::new(false) };
    }

    /// Closes the store (as a locked wallet would) or opens it again.
    #[cfg(test)]
    pub(crate) fn close(closed: bool) {
        CLOSED.with(|c| *c.borrow_mut() = closed);
    }

    pub(super) fn read(key: &str) -> Result<String, String> {
        if CLOSED.with(|c| *c.borrow()) {
            return Err("locked".into());
        }
        Ok(KEPT.with(|kept| kept.borrow().get(key).cloned().unwrap_or_default()))
    }

    pub(super) fn write(key: &str, value: &str) -> Result<(), String> {
        KEPT.with(|kept| kept.borrow_mut().insert(key.into(), value.into()));
        Ok(())
    }

    pub(super) fn remove(key: &str) {
        KEPT.with(|kept| kept.borrow_mut().remove(key));
    }
}
