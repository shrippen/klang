//! What every mode shares: servers, output, sound, mixing, haptics. One YAML file.
//!
//! `~/.config/klang/settings.yaml` (or `$XDG_CONFIG_HOME/klang/settings.yaml`):
//! ```yaml
//! navidrome: { url: http://music.lan:4533, user: me, password: secret }
//! audiomuse: { url: http://music.lan:8000, token: "" }
//! output: { device: null, layout: surround51, volume: 0.8 }
//! loudness: track
//! mix: { mode: smart, crossfade-s: 6, audiomuse: ask }
//! haptik: { url: ws://127.0.0.1:12345 }
//! ```

use std::path::{Path, PathBuf};

use klang_dsp::{DspSettings, Layout};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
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
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Navidrome {
    pub url: String,
    pub user: String,
    pub password: String,
}

/// An empty address means no AudioMuse-AI: no radio, no paths, no server mix plans.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioMuse {
    pub url: String,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    /// A device id from `klang devices`; none is the system default.
    pub device: Option<String>,
    pub layout: Layout,
    pub volume: f32,
}

impl Default for Output {
    fn default() -> Self {
        Output {
            device: None,
            layout: Layout::Stereo,
            volume: 0.8,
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

impl Settings {
    /// What the engine is started with: output device, layout, sound and volume.
    pub(crate) fn engine(&self) -> klang_engine::Config {
        klang_engine::Config {
            device: self.output.device.clone(),
            layout: self.output.layout,
            dsp: self.dsp.clone(),
            volume: self.output.volume,
        }
    }

    /// The settings file, or the defaults when there is none.
    pub fn load(path: &Path) -> Result<Settings, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        serde_norway::from_str(&text).map_err(|e| format!("{}: {}", path.display(), reason(&e)))
    }

    /// Writes the file readable by its owner only: it holds the Navidrome password.
    /// Goes through a temp file next to it, so a crash leaves the old file whole and an
    /// existing file with wider rights ends up 0600 too.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        const OWNER_ONLY: u32 = 0o600;

        let text = serde_norway::to_string(self).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }

        let temp = path.with_extension("yaml.tmp");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(OWNER_ONLY)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        // A temp file left by a crash may have other rights.
        file.set_permissions(std::fs::Permissions::from_mode(OWNER_ONLY))
            .map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut file, text.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&temp, path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        Settings::default().save(&file).unwrap();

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

        let why = Settings::load(&file).unwrap_err();
        let _ = std::fs::remove_dir_all(dir);

        assert!(!why.contains("hunter2"), "{why}");
        assert!(why.contains("line 1"), "{why}");
    }
}
