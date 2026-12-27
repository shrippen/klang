//! What every mode shares: servers, output, sound, mixing, haptics. One YAML file.
//!
//! `~/.config/klang/settings.yaml` (or `$XDG_CONFIG_HOME/klang/settings.yaml`):
//! ```yaml
//! navidrome: { url: http://music.lan:4533, user: me }
//! audiomuse: { url: http://music.lan:8000 }
//! output: { device: null, layout: surround51, volume: 0.8 }
//! loudness: track
//! mix: { mode: smart, crossfade-s: 6, audiomuse: ask }
//! haptik: { url: ws://127.0.0.1:12345 }
//! notify: true
//! transcode: { format: opus, kbps: 128 }   # default: { format: original }
//! ```
//! The Navidrome password and the AudioMuse-AI token live in the system's key store
//! (`secrets.rs`), never in the file. One typed into the file moves there on load.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use klang_dsp::{DspSettings, Layout};
use klang_navidrome::{Codec, Delivery};
use serde::{Deserialize, Serialize};

use crate::secrets::{self, KeyStore, Secret};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub navidrome: Navidrome,
    pub audiomuse: AudioMuse,
    pub output: Output,
    pub loudness: Loudness,
    pub dsp: DspSettings,
    pub mix: Mix,
    pub haptik: Haptik,
    pub cache: Cache,
    /// How song files come from the server; a change applies to songs fetched after it.
    pub transcode: Transcode,
    /// A desktop notification when a new song begins and the window is not the active one.
    pub notify: bool,
    /// A mode begins with a sound of its own; the music waits meanwhile.
    pub ambience: bool,
    /// The secrets as the key store has them, so a save leaves an unchanged one alone.
    #[serde(skip)]
    kept: Kept,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            navidrome: Navidrome::default(),
            audiomuse: AudioMuse::default(),
            output: Output::default(),
            loudness: Loudness::default(),
            dsp: DspSettings::default(),
            mix: Mix::default(),
            haptik: Haptik::default(),
            cache: Cache::default(),
            transcode: Transcode::default(),
            notify: true,
            ambience: true,
            kept: Kept::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Kept {
    password: String,
    token: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Navidrome {
    pub url: String,
    pub user: String,
    /// The address for which the person said yes to a sign-in over http, which others in the
    /// network can read (rules of smart playlists); another address asks anew.
    pub plain_login: String,
    /// From the key store; read from the file only to move it there.
    #[serde(skip_serializing)]
    pub password: String,
}

/// An empty address means no AudioMuse-AI: no radio, no paths, no server mix plans.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioMuse {
    pub url: String,
    /// From the key store; read from the file only to move it there.
    #[serde(skip_serializing)]
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    /// A device id from `klang devices`; none is the system default.
    pub device: Option<String>,
    pub layout: Layout,
    pub volume: f32,
    /// The last volume above silence: what unmuting goes back to. 0 while unknown.
    pub heard: f32,
    /// How the chosen device is opened.
    pub sharing: OutputSharing,
    /// The sample rate of a card open alone.
    pub rates: OutputRates,
}

impl Default for Output {
    fn default() -> Self {
        Output {
            device: None,
            layout: Layout::Stereo,
            volume: 0.8,
            heard: 0.0,
            sharing: OutputSharing::Shared,
            rates: OutputRates::Follow,
        }
    }
}

/// Who else plays through the chosen device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutputSharing {
    #[default]
    Shared,
    /// The card alone: no other program is heard on it.
    Exclusive,
}

/// The sample rate of a card open alone; a shared one keeps the sound server's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutputRates {
    /// Each song's own, with a short pause where it changes.
    #[default]
    Follow,
    /// One for all songs, the others are converted.
    Fixed,
}

impl OutputRates {
    pub(crate) fn engine(self) -> klang_engine::Rates {
        match self {
            OutputRates::Follow => klang_engine::Rates::Follow,
            OutputRates::Fixed => klang_engine::Rates::Fixed,
        }
    }
}

impl Output {
    /// How the chosen device is to be opened. The default one is never taken alone.
    pub(crate) fn asked(&self) -> klang_engine::Sharing {
        match (self.sharing, &self.device) {
            (OutputSharing::Exclusive, Some(_)) => klang_engine::Sharing::Exclusive,
            _ => klang_engine::Sharing::Shared,
        }
    }
}

/// Which ReplayGain value levels the tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Loudness {
    Off,
    #[default]
    Track,
    Album,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MixMode {
    Gapless,
    Crossfade,
    /// Beat-matched where it fits, else a crossfade.
    #[default]
    Smart,
}

/// Whether a smart mix asks AudioMuse-AI for its plan before planning here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AskServer {
    #[default]
    Ask,
    Never,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Mix {
    pub mode: MixMode,
    pub crossfade_s: f64,
    pub audiomuse: AskServer,
    pub style: klang_smartmix::Style,
}

impl Default for Mix {
    fn default() -> Self {
        Mix {
            mode: MixMode::Smart,
            crossfade_s: 6.0,
            audiomuse: AskServer::Ask,
            style: Default::default(),
        }
    }
}

/// An empty address means no haptics.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Haptik {
    pub url: String,
    pub prefs: klang_haptik::Prefs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Cache {
    /// Downloaded audio kept, oldest out first.
    pub audio_gb: f64,
}

impl Default for Cache {
    fn default() -> Self {
        Cache { audio_gb: 4.0 }
    }
}

/// The format the server sends songs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransferFormat {
    /// The file as stored; the bitrate is not used.
    #[default]
    Original,
    Opus,
    Mp3,
}

/// For slow connections: the server converts songs to `format` at most `kbps` kbit/s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transcode {
    pub format: TransferFormat,
    pub kbps: u32,
}

impl Default for Transcode {
    fn default() -> Self {
        Transcode {
            format: TransferFormat::Original,
            kbps: 128,
        }
    }
}

impl Transcode {
    pub(crate) fn delivery(self) -> Delivery {
        let codec = match self.format {
            TransferFormat::Original => return Delivery::Original,
            TransferFormat::Opus => Codec::Opus,
            TransferFormat::Mp3 => Codec::Mp3,
        };

        Delivery::Transcoded {
            codec,
            max_kbps: self.kbps,
        }
    }
}

/// Where the settings live.
pub fn path() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("settings.yaml")
}

/// Where downloads and analyses live.
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache")
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    let base = std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback)
    });
    base.join("klang")
}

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

/// The one settings value of the app and the player. Whoever holds a clone sees what any
/// other sets, so the app reads and writes them with or without an open player.
#[derive(Clone, Default)]
pub struct SettingsCell(Arc<Mutex<Settings>>);

impl SettingsCell {
    pub fn new(settings: Settings) -> SettingsCell {
        SettingsCell(Arc::new(Mutex::new(settings)))
    }

    pub fn get(&self) -> Settings {
        self.0
            .lock()
            .map(|settings| settings.clone())
            .unwrap_or_default()
    }

    /// Only while no player is open: with one, [`crate::Player::set`] writes the cell and
    /// applies the change; this alone would leave the running player behind.
    pub fn set(&self, settings: Settings) {
        if let Ok(mut held) = self.0.lock() {
            *held = settings;
        }
    }

    /// Changes the value in place.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut Settings)) {
        if let Ok(mut held) = self.0.lock() {
            change(&mut held);
        }
    }

    /// [`Settings::save`] of the value held.
    pub fn save(&self, path: &Path, store: KeyStore) -> Result<(), String> {
        let mut held = self.0.lock().map_err(|e| e.to_string())?;
        held.save(path, store)
    }
}

impl Settings {
    /// What the engine is started with: output device, layout, sound and volume.
    pub(crate) fn engine(&self) -> klang_engine::Config {
        klang_engine::Config {
            rates: self.output.rates.engine(),
            device: self.output.device.clone(),
            sharing: self.output.asked(),
            layout: self.output.layout,
            dsp: self.dsp.clone(),
            volume: self.output.volume,
        }
    }

    /// The settings file, or the defaults when there is none, with the secrets from the
    /// key store. A secret still in the file moves to the key store, and the file is
    /// written anew without it.
    pub fn load(path: &Path, store: KeyStore) -> Result<Settings, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::from("{}"),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut settings: Settings = serde_norway::from_str(&text)
            .map_err(|e| format!("{}: {}", path.display(), reason(&e)))?;

        // A secret in the file moves to the key store; one not in the file stays as kept.
        let found = [
            (Secret::NavidromePassword, &settings.navidrome.password),
            (Secret::AudioMuseToken, &settings.audiomuse.token),
        ];
        let mut moved = false;
        for (secret, value) in found {
            if value.is_empty() {
                continue;
            }
            secrets::keep(secret, value, store)?;
            moved = true;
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

        settings.navidrome.password = secrets::read(Secret::NavidromePassword, store)?;
        settings.audiomuse.token = secrets::read(Secret::AudioMuseToken, store)?;
        settings.kept = Kept {
            password: settings.navidrome.password.clone(),
            token: settings.audiomuse.token.clone(),
        };
        Ok(settings)
    }

    /// These settings with the secrets of `other`, and what it knows of the key store:
    /// for settings made anew from their file form, which holds no secrets.
    pub fn with_secrets_of(mut self, other: &Settings) -> Settings {
        self.navidrome.password = other.navidrome.password.clone();
        self.audiomuse.token = other.audiomuse.token.clone();
        self.kept = other.kept.clone();
        self
    }

    /// Keeps the secrets in the key store and writes the rest to the file, readable by
    /// its owner only. Goes through a temp file next to it, so a crash leaves the old
    /// file whole and an existing file with wider rights ends up 0600 too.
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
    fn write(&self, path: &Path) -> Result<(), String> {
        let text = serde_norway::to_string(self).map_err(|e| e.to_string())?;
        // A link (dotfiles) stays a link: what it points to is written.
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        put(&path, &text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Writes `text` to `path` readable by its owner only, through a temp file next to it.
pub(crate) fn put(path: &Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    const OWNER_ONLY: u32 = 0o600;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }

    let temp = path.with_extension("yaml.tmp");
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings file of its own for a test.
    fn file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("klang-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("settings.yaml")
    }

    #[test]
    fn notify_is_on_unless_the_file_says_off() {
        assert!(Settings::default().notify);
        let file = file("notify");
        std::fs::write(&file, "output: { volume: 0.5 }\n").unwrap();
        let kept = Settings::load(&file, KeyStore::Memory).unwrap();
        std::fs::write(&file, "notify: false\n").unwrap();
        let off = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(kept.notify);
        assert!(!off.notify);
    }

    #[test]
    fn the_output_is_shared_unless_the_file_says_exclusive() {
        let file = file("sharing");
        // A file from before the value.
        std::fs::write(&file, "output: { volume: 0.5 }\n").unwrap();
        let old = Settings::load(&file, KeyStore::Memory).unwrap();
        assert_eq!(old.output.sharing, OutputSharing::Shared);

        let mut set = old;
        set.output.device = Some("alsa:front:CARD=USB,DEV=0".into());
        set.output.sharing = OutputSharing::Exclusive;
        set.save(&file, KeyStore::Memory).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let back = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());

        assert!(text.contains("sharing: exclusive"), "{text}");
        assert_eq!(back.output, set.output);
        assert_eq!(back.engine().sharing, klang_engine::Sharing::Exclusive);
    }

    #[test]
    fn a_card_alone_follows_the_songs_rates_unless_the_file_says_fixed() {
        let file = file("rates");
        // A file from before the value.
        std::fs::write(&file, "output: { sharing: exclusive }\n").unwrap();
        let old = Settings::load(&file, KeyStore::Memory).unwrap();
        assert_eq!(old.output.rates, OutputRates::Follow);
        assert_eq!(old.engine().rates, klang_engine::Rates::Follow);

        let mut set = old;
        set.output.rates = OutputRates::Fixed;
        set.save(&file, KeyStore::Memory).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let back = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());

        assert!(text.contains("rates: fixed"), "{text}");
        assert_eq!(back.engine().rates, klang_engine::Rates::Fixed);
    }

    /// The default device is never taken alone; the wish stays kept.
    #[test]
    fn the_engine_starts_shared_without_a_chosen_device() {
        let mut settings = Settings::default();
        settings.output.sharing = OutputSharing::Exclusive;
        assert_eq!(settings.engine().sharing, klang_engine::Sharing::Shared);
    }

    #[test]
    fn transcode_is_original_unless_the_file_says_otherwise() {
        let file = file("transcode");
        std::fs::write(&file, "notify: false\n").unwrap();
        let missing = Settings::load(&file, KeyStore::Memory).unwrap();
        assert_eq!(missing.transcode.delivery(), Delivery::Original);

        let mut set = Settings {
            transcode: Transcode {
                format: TransferFormat::Mp3,
                kbps: 320,
            },
            ..Settings::default()
        };
        set.save(&file, KeyStore::Memory).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let back = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());

        assert!(text.contains("format: mp3"), "{text}");
        assert_eq!(back.transcode, set.transcode);
        assert_eq!(
            back.transcode.delivery(),
            Delivery::Transcoded {
                codec: Codec::Mp3,
                max_kbps: 320
            }
        );
    }

    #[test]
    fn the_password_is_kept_but_never_written_to_the_file() {
        let file = file("secret-save");
        let mut settings = Settings::default();
        settings.navidrome.password = "hunter2".into();
        settings.audiomuse.token = "t0ken".into();
        settings.save(&file, KeyStore::Memory).unwrap();

        let text = std::fs::read_to_string(&file).unwrap();
        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(
            !text.contains("hunter2") && !text.contains("t0ken"),
            "{text}"
        );
        assert_eq!(loaded.navidrome.password, "hunter2");
        assert_eq!(loaded.audiomuse.token, "t0ken");
    }

    #[test]
    fn a_password_in_the_file_moves_to_the_key_store() {
        let file = file("secret-move");
        std::fs::write(
            &file,
            "navidrome: {url: http://x, user: me, password: hunter2}",
        )
        .unwrap();

        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert_eq!(loaded.navidrome.password, "hunter2");
        assert!(!text.contains("hunter2"), "still in the file: {text}");
        assert!(text.contains("http://x"), "the rest was lost: {text}");
    }

    #[test]
    fn a_password_moved_leaves_the_kept_token() {
        let file = file("secret-move-one");
        let mut settings = Settings::default();
        settings.audiomuse.token = "t0ken".into();
        settings.save(&file, KeyStore::Memory).unwrap();
        std::fs::write(&file, "navidrome: {password: hunter2}").unwrap();

        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert_eq!(loaded.navidrome.password, "hunter2");
        assert_eq!(loaded.audiomuse.token, "t0ken");
    }

    #[test]
    fn a_closed_key_store_fails_the_load_and_keeps_the_secret() {
        let file = file("secret-closed");
        let mut settings = Settings::default();
        settings.navidrome.password = "hunter2".into();
        settings.save(&file, KeyStore::Memory).unwrap();

        secrets::memory::close(true);
        let why = Settings::load(&file, KeyStore::Memory).unwrap_err();
        secrets::memory::close(false);
        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(why.contains("key store"), "{why}");
        assert_eq!(loaded.navidrome.password, "hunter2");
    }

    #[test]
    fn a_settings_file_that_is_a_link_keeps_its_password() {
        let file = file("secret-linked");
        let dir = file.parent().unwrap().to_path_buf();
        let target = dir.join("dotfiles.yaml");
        std::fs::write(&target, "navidrome: {password: hunter2}").unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();

        let moved = Settings::load(&file, KeyStore::Memory).unwrap();
        let again = Settings::load(&file, KeyStore::Memory).unwrap();
        let still_link = std::fs::symlink_metadata(&file).unwrap().is_symlink();
        let target_text = std::fs::read_to_string(&target).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(moved.navidrome.password, "hunter2");
        assert_eq!(again.navidrome.password, "hunter2");
        assert!(still_link, "the link became a file");
        assert!(
            !target_text.contains("hunter2"),
            "still in the link's target: {target_text}"
        );
    }

    #[test]
    fn a_file_that_cannot_lose_its_password_says_so() {
        use std::os::unix::fs::PermissionsExt;

        let file = file("secret-read-only");
        let dir = file.parent().unwrap().to_path_buf();
        std::fs::write(&file, "navidrome: {password: hunter2}").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();

        let why = Settings::load(&file, KeyStore::Memory).unwrap_err();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert!(why.contains("by hand"), "{why}");
        assert!(!why.contains("hunter2"), "{why}");
    }

    #[test]
    fn a_change_beside_the_secrets_needs_no_key_store() {
        let file = file("secret-untouched");
        let mut settings = Settings::default();
        settings.navidrome.password = "hunter2".into();
        settings.save(&file, KeyStore::Memory).unwrap();

        settings.output.volume = 0.5;
        secrets::memory::close(true);
        let saved = settings.save(&file, KeyStore::Memory);
        secrets::memory::close(false);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(saved.is_ok(), "{saved:?}");
    }

    #[test]
    fn a_secret_refused_by_a_locked_store_does_not_stop_the_file() {
        let file = file("secret-refused");
        let mut settings = Settings::default();

        secrets::memory::close(true);
        settings.navidrome.password = "hunter2".into();
        let refused = settings.save(&file, KeyStore::Memory);
        settings.output.volume = 0.5;
        let volume = settings.save(&file, KeyStore::Memory);
        secrets::memory::close(false);
        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(
            refused.is_err() && volume.is_err(),
            "the locked store is not reported"
        );
        assert_eq!(loaded.output.volume, 0.5);
    }

    #[test]
    fn a_file_that_cannot_be_written_is_named() {
        use std::os::unix::fs::PermissionsExt;

        let file = file("secret-unwritable");
        let dir = file.parent().unwrap().to_path_buf();
        let locked = dir.join("dotfiles");
        std::fs::create_dir_all(&locked).unwrap();
        let target = locked.join("klang.yaml");
        std::fs::write(&target, "{}").unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();

        let why = Settings::default()
            .save(&file, KeyStore::Memory)
            .unwrap_err();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert!(why.contains("klang.yaml"), "{why}");
    }

    #[test]
    fn clearing_a_password_in_a_closed_key_store_fails() {
        let file = file("secret-clear-closed");
        let mut settings = Settings::default();
        settings.navidrome.password = "hunter2".into();
        settings.save(&file, KeyStore::Memory).unwrap();

        settings.navidrome.password.clear();
        secrets::memory::close(true);
        let cleared = settings.save(&file, KeyStore::Memory);
        secrets::memory::close(false);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(cleared.is_err(), "the old password would come back");
    }

    #[test]
    fn a_password_cleared_is_gone_from_the_key_store() {
        let file = file("secret-clear");
        let mut settings = Settings::default();
        settings.navidrome.password = "hunter2".into();
        settings.save(&file, KeyStore::Memory).unwrap();
        settings.navidrome.password.clear();
        settings.save(&file, KeyStore::Memory).unwrap();

        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert_eq!(loaded.navidrome.password, "");
    }

    #[test]
    fn an_empty_file_is_the_defaults() {
        let settings: Settings = serde_norway::from_str("{}").unwrap();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn settings_round_trip() {
        let mut settings = Settings::default();
        settings.output.layout = Layout::Surround51;
        settings.mix.mode = MixMode::Crossfade;
        let text = serde_norway::to_string(&settings).unwrap();
        assert_eq!(serde_norway::from_str::<Settings>(&text).unwrap(), settings);
    }

    #[test]
    fn save_leaves_an_existing_file_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("klang-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.yaml");
        std::fs::write(&file, "{}").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();

        Settings::default().save(&file, KeyStore::Memory).unwrap();

        let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn a_load_error_does_not_quote_the_values() {
        let dir = std::env::temp_dir().join(format!("klang-settings-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.yaml");
        std::fs::write(&file, "output: {volume: hunter2}").unwrap();

        let why = Settings::load(&file, KeyStore::Memory).unwrap_err();
        let _ = std::fs::remove_dir_all(dir);

        assert!(!why.contains("hunter2"), "{why}");
        assert!(why.contains("line 1"), "{why}");
    }
}
