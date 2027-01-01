//! The settings on disk: loading and saving the file, the secrets to and from the key
//! store, and the one way klang writes a file only its owner may read.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_norway::Mapping;

use super::merge::{MOVED_NAMES, Seen};
use super::{Kept, Settings, old};
use crate::keep::{self, SoundOwner};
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

/// The settings in `text`, and the text as klang reads it: a profile in the equalizer is
/// moved to the headphones' curve first (`old.rs`).
fn parse(path: &Path, text: String) -> Result<(Settings, String), String> {
    let read = |text: &str| -> Result<Settings, String> {
        serde_norway::from_str(text).map_err(|e| format!("{}: {}", path.display(), reason(&e)))
    };
    // As it stands first: an error then names the file's own line.
    let settings = read(&text)?;

    match old::curves_apart(&text) {
        Some(apart) => Ok((read(&apart)?, apart)),
        None => Ok((settings, text)),
    }
}

/// The owner as it stands in the settings: where builds between 0.1 and 0.2 kept it, and
/// where a save puts a new one until its own file says it. Both names are written, so that
/// nobody's can be said too.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct InSettings {
    eq_device: Option<String>,
    eq_left: Option<String>,
}

/// None: the settings' `text` says nothing of an owner.
fn owner_in(text: &str) -> Option<SoundOwner> {
    let all: Mapping = serde_norway::from_str(text).ok()?;
    if !MOVED_NAMES.iter().any(|name| all.contains_key(*name)) {
        return None;
    }
    let said: InSettings = serde_norway::from_str(text).unwrap_or_default();
    Some(SoundOwner {
        device: said.eq_device,
        last: said.eq_left,
    })
}

/// Whose the stored secret is, if not `account`'s: `of`, unless the file had the secret
/// itself (`moved`), which is `account`'s.
fn whose(of: &str, moved: &str, account: String) -> String {
    match moved.is_empty() && of != account {
        true => of.to_string(),
        false => String::new(),
    }
}

/// What a save did to the mark whose the stored secret is.
#[derive(PartialEq)]
enum Mark {
    AsWas,
    Off,
}

/// The secret is stored for the account set: `of` names no other any more.
fn taken_off(of: &mut String) -> Mark {
    match std::mem::take(of).is_empty() {
        true => Mark::AsWas,
        false => Mark::Off,
    }
}

/// Whether `secret` goes to the key store, which holds `kept`, or another account's (`of`):
/// that one is replaced by a secret, never removed by none.
fn must_keep(secret: &str, kept: &str, of: &str) -> bool {
    match of.is_empty() {
        true => secret != kept,
        false => !secret.is_empty(),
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
        let (mut settings, text) = parse(path, text)?;
        settings.seen = Seen::of(&text, &settings);
        settings.read_sound_owner(path, &text);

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
        let (password_of, token_of) = (
            whose(
                &settings.navidrome.password_of,
                &settings.navidrome.password,
                settings.navidrome.account(),
            ),
            whose(
                &settings.audiomuse.token_of,
                &settings.audiomuse.token,
                settings.audiomuse.account(),
            ),
        );
        settings.navidrome.password_of = password_of;
        settings.audiomuse.token_of = token_of;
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
        let (mut password, mut token, locked) = match read {
            Ok((password, token)) => (password, token, None),
            Err(why) => (String::new(), String::new(), Some(why)),
        };
        // Another server's is not shown, not sent and not touched.
        if !settings.navidrome.password_of.is_empty() {
            password.clear();
        }
        if !settings.audiomuse.token_of.is_empty() {
            token.clear();
        }
        settings.kept = Kept {
            password: password.clone(),
            token: token.clone(),
        };
        settings.navidrome.password = password;
        settings.audiomuse.token = token;
        Ok((settings, locked))
    }

    /// Whose sound `dsp` is: what the settings' `text` says is the newer, else its own file.
    fn read_sound_owner(&mut self, path: &Path, text: &str) {
        let owner = owner_in(text)
            .or_else(|| keep::read_owner(&keep::owner_file(path)))
            .unwrap_or_default();
        self.eq_device = owner.device;
        self.eq_left = owner.last;
    }

    /// Keeps the secrets in the key store and writes the rest to the file, readable by
    /// its owner only. What the file held and this klang does not know stays (`merge.rs`).
    /// Goes through a temp file next to it, so a crash leaves the old file whole and an
    /// existing file with wider rights ends up 0600 too.
    /// Only a secret that changed goes to the key store, after the file: a locked store
    /// does not stop a change of the volume, it is only reported. Neither does the file
    /// beside them that says whose the sound is.
    pub fn save(&mut self, path: &Path, store: KeyStore) -> Result<(), String> {
        self.keep_device_eq();
        let mut owner_left = self.write(path)?;
        let kept = [self.keep_password(store), self.keep_token(store)];
        // A mark taken off, also where the other secret failed.
        if kept.contains(&Ok(Mark::Off)) {
            owner_left = self.write(path)?;
        }
        let failed = kept.into_iter().find_map(Result::err).or(owner_left);
        failed.map_or(Ok(()), Err)
    }

    fn keep_password(&mut self, store: KeyStore) -> Result<Mark, String> {
        let (server, kept) = (&mut self.navidrome, &mut self.kept.password);
        if !must_keep(&server.password, kept, &server.password_of) {
            return Ok(Mark::AsWas);
        }
        secrets::keep(Secret::NavidromePassword, &server.password, store)?;
        kept.clone_from(&server.password);
        Ok(taken_off(&mut server.password_of))
    }

    fn keep_token(&mut self, store: KeyStore) -> Result<Mark, String> {
        let (server, kept) = (&mut self.audiomuse, &mut self.kept.token);
        if !must_keep(&server.token, kept, &server.token_of) {
            return Ok(Mark::AsWas);
        }
        secrets::keep(Secret::AudioMuseToken, &server.token, store)?;
        kept.clone_from(&server.token);
        Ok(taken_off(&mut server.token_of))
    }

    /// The file without secrets, and whose sound it holds. A new owner stands in the
    /// settings, beside its sound, until its own file says it: wherever this stops, no
    /// device is taken for another. An error names the settings file; `Some` is why only
    /// the owner's file was not written.
    ///
    /// ```text
    ///   settings.yaml  dsp of b, eq-device: b     one step
    ///   eq-device.yaml device: b
    ///   settings.yaml  dsp of b
    /// ```
    fn write(&mut self, path: &Path) -> Result<Option<String>, String> {
        let (text, seen) = self.seen.written(self).map_err(|e| e.to_string())?;
        // A link (dotfiles) stays a link: what it points to is written.
        let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let settings =
            |text: &str| put(&target, text).map_err(|e| format!("{}: {e}", target.display()));
        let file = keep::owner_file(path);
        let owner = SoundOwner {
            device: self.eq_device.clone(),
            last: self.eq_left.clone(),
        };

        if keep::read_owner(&file).unwrap_or_default() == owner {
            settings(&text)?;
            self.seen = seen;
            return Ok(None);
        }

        let said = InSettings {
            eq_device: owner.device.clone(),
            eq_left: owner.last.clone(),
        };
        let said = serde_norway::to_string(&said).map_err(|e| e.to_string())?;
        settings(&(text.clone() + &said))?;
        self.seen = seen;
        if let Err(why) = keep::write_owner(&file, &owner) {
            return Ok(Some(why));
        }

        settings(&text)?;
        Ok(None)
    }
}

/// The rights of a file only its owner reads.
pub(crate) const OWNER_ONLY: u32 = 0o600;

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
