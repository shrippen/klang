//! The one seam to the system's key store: passwords and tokens live there, never in a
//! file. Each secret is filed under the settings file it belongs to, so a second settings
//! file (a test's, say) never touches the first one's secrets.
//!
//! ```text
//!  Settings::load/save ─▶ secrets::read/keep(Secret, file) ─▶ key store (Secret Service)
//! ```
//! In this crate's own tests the key store is a map in memory: they never reach the
//! person's.

use std::path::Path;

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

/// The key under which `secret` of the settings in `file` is kept.
fn key(secret: Secret, file: &Path) -> String {
    format!("{} {}", secret.name(), file.display())
}

/// `secret` of the settings in `file`; empty when none is kept or the store is closed.
pub(crate) fn read(secret: Secret, file: &Path) -> String {
    store::read(&key(secret, file)).unwrap_or_default()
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

/// The system's key store.
#[cfg(not(test))]
mod store {
    /// The service every klang secret is filed under.
    const SERVICE: &str = "klang";

    fn entry(key: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, key).map_err(|e| e.to_string())
    }

    pub(super) fn read(key: &str) -> Option<String> {
        entry(key).ok()?.get_password().ok()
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

/// A map in memory, per test thread, standing in for the key store.
#[cfg(test)]
pub(crate) mod store {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static KEPT: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    }

    pub(crate) fn read(key: &str) -> Option<String> {
        KEPT.with(|kept| kept.borrow().get(key).cloned())
    }

    pub(super) fn write(key: &str, value: &str) -> Result<(), String> {
        KEPT.with(|kept| kept.borrow_mut().insert(key.into(), value.into()));
        Ok(())
    }

    pub(super) fn remove(key: &str) {
        KEPT.with(|kept| kept.borrow_mut().remove(key));
    }
}
