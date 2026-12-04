//! The one seam to the system's key store: passwords and tokens live there, never in a
//! file. Each secret has one fixed key: whatever path or link reaches the settings file,
//! and however it is written, the secret is found.
//!
//! ```text
//!  Settings::load/save ─▶ secrets::read/keep(Secret) ─▶ key store (Secret Service)
//! ```
//! In this crate's tests, and after `keep_secrets_in_memory` (which only tests of other
//! crates call), the key store is a map in memory: tests never reach the person's.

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

/// `secret`; empty when none is kept. An error when the store
/// cannot be read (none running, locked): an empty secret then would be wrong, and the
/// next save would remove the kept one.
pub(crate) fn read(secret: Secret) -> Result<String, String> {
    store::read(secret.name()).map_err(|why| format!("key store: {why}"))
}

/// Keeps `value` as `secret`; an empty value removes it.
/// Removing what is not there is no error; a closed store is, or the old secret would
/// come back on the next load.
pub(crate) fn keep(secret: Secret, value: &str) -> Result<(), String> {
    let key = secret.name();
    let kept = match value.is_empty() {
        true => store::remove(key),
        false => store::write(key, value),
    };
    kept.map_err(|why| format!("key store: {why}"))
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

    pub(super) fn remove(key: &str) -> Result<(), String> {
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

    pub(super) fn remove(key: &str) -> Result<(), String> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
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
        if CLOSED.with(|c| *c.borrow()) {
            return Err("locked".into());
        }
        KEPT.with(|kept| kept.borrow_mut().insert(key.into(), value.into()));
        Ok(())
    }

    pub(super) fn remove(key: &str) -> Result<(), String> {
        if CLOSED.with(|c| *c.borrow()) {
            return Err("locked".into());
        }
        KEPT.with(|kept| kept.borrow_mut().remove(key));
        Ok(())
    }
}
