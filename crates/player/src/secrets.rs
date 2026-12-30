//! The one seam to the system's key store: passwords and tokens live there, never in a
//! file. Each secret has one fixed key: whatever path or link reaches the settings file,
//! and however it is written, the secret is found.
//!
//! ```text
//!  Settings::load/save(KeyStore) ─▶ secrets::read/keep ─▶ System: Secret Service
//!                                                      └▶ Memory: a map, for tests
//! ```
//! Every caller names the store, so no test reaches the person's by forgetting.

/// Where secrets are kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyStore {
    /// The system's key store (Secret Service; KWallet serves it): for every program.
    System,
    /// A map in memory, per thread: for tests, never the person's key store.
    Memory,
    /// None answers, as on a system without one: for tests.
    Closed,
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
pub(crate) fn read(secret: Secret, store: KeyStore) -> Result<String, String> {
    let read = match store {
        KeyStore::System => system::read(secret.name()),
        KeyStore::Memory => memory::read(secret.name()),
        KeyStore::Closed => Err(NONE_ANSWERS.into()),
    };
    read.map_err(|why| format!("key store: {why}"))
}

/// Keeps `value` as `secret`; an empty value removes it.
/// Removing what is not there is no error; a closed store is, or the old secret would
/// come back on the next load.
pub(crate) fn keep(secret: Secret, value: &str, store: KeyStore) -> Result<(), String> {
    let key = secret.name();
    let kept = match (store, value.is_empty()) {
        (KeyStore::System, true) => system::remove(key),
        (KeyStore::System, false) => system::write(key, value),
        (KeyStore::Memory, true) => memory::remove(key),
        (KeyStore::Memory, false) => memory::write(key, value),
        (KeyStore::Closed, _) => Err(NONE_ANSWERS.into()),
    };
    kept.map_err(|why| format!("key store: {why}"))
}

const NONE_ANSWERS: &str = "no key store";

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

    #[cfg(test)]
    mod tests {
        use keyring::secret_service::SsCredential;

        use super::super::Secret;
        use super::entry;

        /// What the system's key store is asked for. Renamed, klang starts without its
        /// passwords and says nothing. Making an entry asks the store nothing.
        #[test]
        fn secrets_keep_the_names_0_1_filed_them_under() {
            let kept = [
                (Secret::NavidromePassword, "navidrome-password"),
                (Secret::AudioMuseToken, "audiomuse-token"),
            ];
            for (secret, user) in kept {
                let entry = entry(secret.name()).unwrap();
                let credential = entry.get_credential().downcast_ref::<SsCredential>();
                let expected = [
                    ("service", "klang"),
                    ("username", user),
                    ("target", "default"),
                    ("application", "rust-keyring"),
                ];
                let expected = expected.map(|(name, value)| (name.into(), value.into()));
                assert_eq!(
                    credential.expect("Secret Service").attributes,
                    expected.into()
                );
            }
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
