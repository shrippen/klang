//! The settings on disk: loading and saving the file, the secrets to and from the key
//! store, and the one way klang writes a file only its owner may read.

use std::path::Path;

use super::merge::Seen;
use super::{Kept, Settings};
use crate::secrets::{self, KeyStore, Secret};

/// Where a file is wrong, not what it says: the message of a type error quotes the value,
/// and the value may be the password.
fn reason(error: &serde_norway::Error) -> String {
    match error.location() {
        Some(at) => format!(
            "not valid settings at line {}, column {}",
            at.line(),
            at.column()
        ),
        None => "not valid settings".into(),
    }
}

impl Settings {
    /// The settings file, or the defaults when there is none, with the secrets from the
    /// key store. A secret still in the file moves to the key store, and the file is
    /// written anew without it.
    pub fn load(path: &Path, store: KeyStore) -> Result<Settings, String> {
        match Settings::load_or_locked(path, store)? {
            (settings, None) => Ok(settings),
            (_, Some(why)) => Err(why),
        }
    }

    /// As [`Settings::load`], but a key store that does not answer costs no settings: the
    /// file's stand, with why. Secrets written in the file then stay there and come along;
    /// the caller must not [`Settings::save`], which would drop them from it.
    pub fn load_or_locked(
        path: &Path,
        store: KeyStore,
    ) -> Result<(Settings, Option<String>), String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::from("{}"),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut settings: Settings = serde_norway::from_str(&text)
            .map_err(|e| format!("{}: {}", path.display(), reason(&e)))?;
        settings.seen = Seen::of(&text, &settings);

        // A secret in the file moves to the key store; one not in the file stays as kept.
        let found = [
            (Secret::NavidromePassword, &settings.navidrome.password),
            (Secret::AudioMuseToken, &settings.audiomuse.token),
        ];
        let mut moved = false;
        let mut refused = None;
        for (secret, value) in found {
            if value.is_empty() {
                continue;
            }
            if let Err(why) = secrets::keep(secret, value, store) {
                refused = Some(why);
                break;
            }
            moved = true;
        }
        if refused.is_some() {
            return Ok((settings, refused));
        }
        if moved {
            settings.write(path).map_err(|why| {
                format!(
                    "{}: the secrets went to the key store, but the file cannot be written \
                     without them ({why}); take them out of it by hand",
                    path.display()
                )
            })?;
        }

        let read = secrets::read(Secret::NavidromePassword, store)
            .and_then(|password| Ok((password, secrets::read(Secret::AudioMuseToken, store)?)));
        let (password, token, locked) = match read {
            Ok((password, token)) => (password, token, None),
            Err(why) => (String::new(), String::new(), Some(why)),
        };
        settings.kept = Kept {
            password: password.clone(),
            token: token.clone(),
        };
        settings.navidrome.password = password;
        settings.audiomuse.token = token;
        Ok((settings, locked))
    }

    /// Keeps the secrets in the key store and writes the rest to the file, readable by
    /// its owner only. What the file held and this klang does not know stays (`merge.rs`).
    /// Goes through a temp file next to it, so a crash leaves the old file whole and an
    /// existing file with wider rights ends up 0600 too.
    /// Only a secret that changed goes to the key store, after the file: a locked store
    /// does not stop a change of the volume, it is only reported.
    pub fn save(&mut self, path: &Path, store: KeyStore) -> Result<(), String> {
        self.write(path)?;
        if self.navidrome.password != self.kept.password {
            secrets::keep(Secret::NavidromePassword, &self.navidrome.password, store)?;
            self.kept.password = self.navidrome.password.clone();
        }
        if self.audiomuse.token != self.kept.token {
            secrets::keep(Secret::AudioMuseToken, &self.audiomuse.token, store)?;
            self.kept.token = self.audiomuse.token.clone();
        }
        Ok(())
    }

    /// The file without secrets; an error names the file it could not write.
    fn write(&mut self, path: &Path) -> Result<(), String> {
        let (merged, seen) = self.seen.merged(self).map_err(|e| e.to_string())?;
        let text = serde_norway::to_string(&merged).map_err(|e| e.to_string())?;
        // A link (dotfiles) stays a link: what it points to is written.
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        put(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
        self.seen = seen;
        Ok(())
    }
}

/// [`write_private`] to a file whose folder may not be there yet.
pub(crate) fn put(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_private(path, text)
}

/// Writes `text` to `path` readable by its owner only, through a temp file next to it.
/// The folder must be there.
pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    const OWNER_ONLY: u32 = 0o600;

    let temp = path.with_added_extension("tmp");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(OWNER_ONLY)
        .open(&temp)?;
    // A temp file left by a crash may have other rights.
    file.set_permissions(std::fs::Permissions::from_mode(OWNER_ONLY))?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    std::fs::rename(&temp, path)
}
