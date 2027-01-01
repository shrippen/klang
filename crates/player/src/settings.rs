//! What every mode shares: servers, output, sound, mixing, haptics. One YAML file.
//!
//! `~/.config/klang/settings.yaml` (or `$XDG_CONFIG_HOME/klang/settings.yaml`):
//! ```yaml
//! navidrome: { url: http://music.lan:4533, user: me }
//! audiomuse: { url: http://music.lan:8000 }
//! output: { device: null, layout: surround51, volume: 0.8 }
//! loudness: smart
//! mix: { mode: smart, crossfade-s: 6, audiomuse: ask }
//! haptics: { url: ws://127.0.0.1:12345 }
//! head: { follow: true, source: webcam, camera: null }
//! notify: true
//! theme: { brightness: light, accent: violet, tone: cool, from: cover }
//! transcode: { format: opus, kbps: 128 }   # default: { format: original }
//! frame-rate: 30                            # 30, 60 (default), 120 or screen
//! ```
//! The Navidrome password and the AudioMuse-AI token live in the system's key store
//! (`secrets.rs`), never in the file. One typed into the file moves there on load.

use klang_navidrome::{Consent, SignInFor};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use klang_dsp::settings::EqSettings;
use klang_dsp::{DspSettings, Layout, Loose, known, known_some};
use klang_navidrome::{Codec, Delivery};
use serde::{Deserialize, Serialize};

use crate::secrets::KeyStore;

mod file;
mod merge;

pub use file::write_private;
pub(crate) use file::{OWNER_ONLY, put};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub navidrome: Navidrome,
    pub audiomuse: AudioMuse,
    pub output: Output,
    #[serde(deserialize_with = "known")]
    pub loudness: Loudness,
    pub dsp: DspSettings,
    pub mix: Mix,
    #[serde(rename = "haptics")]
    pub haptik: Haptik,
    pub head: HeadTracking,
    pub cache: Cache,
    /// How song files come from the server; a change applies to songs fetched after it.
    pub transcode: Transcode,
    /// A desktop notification when a new song begins and the window is not the active one.
    pub notify: bool,
    /// A mode begins with a sound of its own; the music waits meanwhile.
    pub ambience: bool,
    /// The own look; the window draws it, nothing here does.
    pub theme: Theme,
    /// The DJ puts songs of its choosing between the person's own.
    #[serde(deserialize_with = "known")]
    pub dj: Dj,
    /// Which songs the DJ brings.
    #[serde(deserialize_with = "known")]
    pub dj_mode: DjMode,
    /// The player offers another tempo for the songs, at the same pitch.
    pub tempo_button: bool,
    /// Beside the seek line stands the time left, not the length; the window's, nothing
    /// here reads it.
    pub time_left: bool,
    /// A song tapped in a list is played alone, not the list from there; the window's too.
    pub tap_plays_one: bool,
    /// How many pictures a second 3D scenes and Milkdrop draw at most; the window's, too.
    pub frame_rate: FrameRate,
    /// The yes to asking Radio Browser for the internet radios of the world; without it
    /// nothing is asked.
    pub radio_browser: bool,
    /// The yes to loading the headphone profiles of OPRA; without it nothing is asked.
    pub opra: bool,
    /// The profile of OPRA that `dsp.eq` and the preamp are, as "Model · Author"; a change
    /// of either by hand takes it away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eq_profile: Option<String>,
    /// The equalizer and preamp follow the output device; off, one for all.
    pub eq_per_device: bool,
    /// What each output device heard so far sounds like, by its id or `sink:…`; `dsp`
    /// holds that of the one open.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub device_eqs: BTreeMap<String, DeviceEq>,
    /// The device `dsp.eq` and the preamp belong to; none while they belong to none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eq_device: Option<String>,
    /// The last device `dsp.eq` belonged to, while it is not known what is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eq_left: Option<String>,
    /// The secrets as the key store has them, so a save leaves an unchanged one alone.
    #[serde(skip)]
    kept: Kept,
    /// The file these settings are from, so a save keeps what is unknown in it.
    #[serde(skip)]
    seen: merge::Seen,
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
            head: HeadTracking::default(),
            cache: Cache::default(),
            transcode: Transcode::default(),
            notify: true,
            ambience: true,
            theme: Theme::default(),
            dj: Dj::default(),
            dj_mode: DjMode::default(),
            tempo_button: false,
            time_left: false,
            tap_plays_one: false,
            frame_rate: FrameRate::default(),
            radio_browser: false,
            opra: false,
            eq_profile: None,
            eq_per_device: true,
            device_eqs: BTreeMap::new(),
            eq_device: None,
            eq_left: None,
            kept: Kept::default(),
            seen: merge::Seen::default(),
        }
    }
}

/// The sound one output device is heard with.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DeviceEq {
    pub preamp_db: f32,
    pub eq: EqSettings,
    /// As `Settings::eq_profile`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// How often the DJ brings a guest: every sixth, fourth or second song.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dj {
    #[default]
    Off,
    Rare,
    Sometimes,
    Often,
}

impl Dj {
    /// Every how many songs is a guest; none while off.
    pub fn every(self) -> Option<usize> {
        match self {
            Dj::Off => None,
            Dj::Rare => Some(6),
            Dj::Sometimes => Some(4),
            Dj::Often => Some(2),
        }
    }
}

/// Which DJ: what its guests are. Each has its entry in `core/dj/modes.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DjMode {
    /// Unheard and proven songs take turns.
    #[default]
    Discover,
    /// The nearest in sound, however often heard.
    Similar,
    SameArtist,
    /// Alike and at most three years apart.
    SameTime,
    /// Between the song before and the one after, by sound.
    Bridge,
    /// Several that sound like the song before.
    Mood,
}

#[derive(Clone, PartialEq, Default)]
struct Kept {
    password: String,
    token: String,
}

#[derive(Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Navidrome {
    pub url: String,
    pub user: String,
    /// The address for which the person said yes to a sign-in over http, which others in the
    /// network can read, for the rules of smart playlists only; another address asks anew.
    /// klang 0.1 asked no more than that.
    pub plain_login: String,
    /// The same for reading what was heard, which klang does on its own too (at its start,
    /// for one); it covers the rules as well.
    pub plain_login_plays: String,
    /// Whose password the key store holds, as [`Navidrome::account`] says it, from a change
    /// of `url` or `user` until one is stored for them. Else empty.
    pub password_of: String,
    /// From the key store; read from the file only to move it there.
    #[serde(skip_serializing)]
    pub password: String,
}

/// Who signs in where: a secret is for one account.
fn account(user: &str, url: &str) -> String {
    format!("{user}@{url}")
}

impl Navidrome {
    pub fn account(&self) -> String {
        account(&self.user, &self.url)
    }
}

impl AudioMuse {
    /// It has no users.
    pub fn account(&self) -> String {
        account("", &self.url)
    }
}

/// How `{:?}` shows a secret: whether there is one.
fn hidden(secret: &str) -> &'static str {
    if secret.is_empty() { "" } else { "***" }
}

impl fmt::Debug for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kept")
            .field("password", &hidden(&self.password))
            .field("token", &hidden(&self.token))
            .finish()
    }
}

impl fmt::Debug for Navidrome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Navidrome")
            .field("url", &self.url)
            .field("user", &self.user)
            .field("plain_login", &self.plain_login)
            .field("plain_login_plays", &self.plain_login_plays)
            .field("password_of", &self.password_of)
            .field("password", &hidden(&self.password))
            .finish()
    }
}

impl fmt::Debug for AudioMuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioMuse")
            .field("url", &self.url)
            .field("token_of", &self.token_of)
            .field("token", &hidden(&self.token))
            .finish()
    }
}

/// An empty address means no AudioMuse-AI: no radio, no paths, no server mix plans.
#[derive(Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioMuse {
    pub url: String,
    /// As [`Navidrome::password_of`], for the token.
    #[serde(rename = "token-of")]
    pub token_of: String,
    /// From the key store; read from the file only to move it there.
    #[serde(skip_serializing)]
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    /// A device id from `klang-cli devices`; none is the system default.
    pub device: Option<String>,
    #[serde(deserialize_with = "known")]
    pub layout: Layout,
    pub volume: f32,
    /// The last volume above silence: what unmuting goes back to. 0 while unknown.
    pub heard: f32,
    #[serde(deserialize_with = "known")]
    /// How the chosen device is opened.
    pub sharing: OutputSharing,
    #[serde(deserialize_with = "known")]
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
    Track,
    Album,
    /// The album's while an album plays, else the track's.
    #[default]
    Smart,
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
    #[serde(deserialize_with = "known")]
    pub mode: MixMode,
    pub crossfade_s: f64,
    #[serde(deserialize_with = "known")]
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

/// On headphones the music stays where it is while the head turns.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "HeadWritten")]
pub struct HeadTracking {
    /// Off until the person says yes: it may switch a camera on.
    pub follow: bool,
    pub source: klang_head::Source,
    /// The name of the camera to look through; none is the first there is, whose name is
    /// put here once it works.
    pub camera: Option<String>,
    /// The middle set for a camera, by its name; without one it is where the head looks first.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub middles: BTreeMap<String, Middle>,
}

/// Where the listener's middle is for one camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Middle {
    /// The head looking there, in the camera's frame: a quaternion [w, x, y, z].
    pub front: [f32; 4],
    /// Where the camera stands from that middle, in degrees: to the right, and up.
    pub yaw: f32,
    pub pitch: f32,
}

/// [`HeadTracking`] as the file has it; `source` is none for one klang does not know.
#[derive(Deserialize)]
#[serde(default)]
struct HeadWritten {
    follow: bool,
    #[serde(deserialize_with = "known_some")]
    source: Option<klang_head::Source>,
    camera: Option<String>,
    middles: BTreeMap<String, Middle>,
}

impl Default for HeadWritten {
    fn default() -> Self {
        HeadWritten {
            follow: false,
            source: Some(klang_head::Source::default()),
            camera: None,
            middles: BTreeMap::new(),
        }
    }
}

impl From<HeadWritten> for HeadTracking {
    /// The yes was to a source: for one klang does not know it follows nothing, rather
    /// than switch on a camera nobody agreed to.
    fn from(written: HeadWritten) -> Self {
        HeadTracking {
            follow: written.follow && written.source.is_some(),
            source: written.source.unwrap_or_default(),
            camera: written.camera,
            middles: written.middles,
        }
    }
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
    #[serde(deserialize_with = "known")]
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

/// Pictures a second of what draws in 3D, and of Milkdrop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Loose")]
pub enum FrameRate {
    #[serde(rename = "30")]
    Thirty,
    #[default]
    #[serde(rename = "60")]
    Sixty,
    #[serde(rename = "120")]
    HundredTwenty,
    /// As many as the screen shows.
    #[serde(rename = "screen")]
    Screen,
}

/// `frame-rate` as written: a number or a word; anything else is the default.
impl From<Loose> for FrameRate {
    fn from(written: Loose) -> FrameRate {
        let word = match written {
            Loose::Text(word) => word,
            Loose::Whole(number) => number.to_string(),
            _ => return FrameRate::default(),
        };
        match word.as_str() {
            "30" => FrameRate::Thirty,
            "120" => FrameRate::HundredTwenty,
            "screen" => FrameRate::Screen,
            _ => FrameRate::Sixty,
        }
    }
}

/// The window's look: its style and the colours of the style "own".
/// Style, accent and tone are the window's words (`theme.js`, Kante's names); one it does
/// not know shows as Kante's own and stays as written. Anything
/// else unknown here reads as the default, so a look never keeps the file from being read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Loose")]
pub struct Theme {
    /// "system", "kante", "kante-light" or "own".
    pub style: String,
    pub brightness: Brightness,
    /// Also what shows where the cover gives no colour.
    pub accent: String,
    pub tone: String,
    pub from: AccentFrom,
    /// A ready colour scheme's id (`theme.js`), "" for none.
    pub scheme: String,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            style: "kante".into(),
            brightness: Brightness::Dark,
            accent: "yellow".into(),
            tone: "warm".into(),
            from: AccentFrom::Chosen,
            scheme: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Brightness {
    #[default]
    Dark,
    Light,
}

/// Where the accent comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccentFrom {
    /// The one picked.
    #[default]
    Chosen,
    /// The cover of what plays, changing with it.
    Cover,
}

/// `theme` as written: a map of words, or anything else.
impl From<Loose> for Theme {
    fn from(written: Loose) -> Theme {
        let mut theme = Theme::default();
        let Loose::Map(map) = written else {
            return theme;
        };

        for (key, word) in map {
            let Loose::Text(text) = word else {
                continue;
            };
            match key.as_str() {
                "brightness" if text == "light" => theme.brightness = Brightness::Light,
                "from" if text == "cover" => theme.from = AccentFrom::Cover,
                "style" => theme.style = text,
                "accent" => theme.accent = text,
                "tone" => theme.tone = text,
                "scheme" => theme.scheme = text,
                _ => {}
            }
        }
        theme
    }
}

/// Where the settings live.
pub fn path() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("settings.yaml")
}

/// Where what the person has fetched to keep lives.
pub(crate) fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

/// Where downloads and analyses live.
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache")
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    under(std::env::var_os(var), home, fallback)
}

/// klang's folder below the XDG folder `set`, or below `fallback` in `home`.
fn under(set: Option<OsString>, home: OsString, fallback: &str) -> PathBuf {
    // The XDG rules ignore a relative value, an empty one too.
    let base = set
        .map(PathBuf::from)
        .filter(|set| set.is_absolute())
        .unwrap_or_else(|| PathBuf::from(home).join(fallback));
    base.join("klang")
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

    /// Reads and writes in one step: nothing changes the value in between. `make` must not
    /// wait for anything. With a player, [`crate::Player::take_settings`] applies it.
    pub fn change<T>(&self, make: impl FnOnce(&mut Settings) -> T) -> T {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        make(&mut held)
    }

    /// Changes the value in place.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut Settings)) {
        if let Ok(mut held) = self.0.lock() {
            change(&mut held);
        }
    }

    /// As [`SettingsCell::edit`], but leaves it where the value is taken, e.g. by a save
    /// that waits for the key store.
    pub(crate) fn try_edit(&self, change: impl FnOnce(&mut Settings)) {
        if let Ok(mut held) = self.0.try_lock() {
            change(&mut held);
        }
    }

    /// The address the person allows a sign-in over http at for `purpose`, as it is now.
    fn allowed_at(&self, purpose: SignInFor) -> String {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match purpose {
            SignInFor::Rules => held.navidrome.plain_login.clone(),
            SignInFor::Plays => held.navidrome.plain_login_plays.clone(),
        }
    }

    /// What a client asks before it signs in: always the value held, never a copy.
    pub(crate) fn consent(&self) -> Consent {
        let cell = self.clone();
        Arc::new(move |purpose| cell.allowed_at(purpose))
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

    /// The equalizer and preamp heard now.
    pub(crate) fn device_eq(&self) -> DeviceEq {
        DeviceEq {
            preamp_db: self.dsp.preamp_db,
            eq: self.dsp.eq.clone(),
            profile: self.eq_profile.clone(),
        }
    }

    /// What is heard, kept under the device it belongs to.
    pub(crate) fn keep_device_eq(&mut self) {
        if let Some(device) = self.eq_device.clone().filter(|_| self.eq_per_device) {
            let heard = self.device_eq();
            self.device_eqs.insert(device, heard);
        }
    }

    pub(crate) fn hear(&mut self, sound: DeviceEq) {
        self.dsp.preamp_db = sound.preamp_db;
        self.eq_profile = sound.profile;
        self.dsp.eq = sound.eq;
    }

    /// These settings with the secrets of `other`, and what it knows of the key store and
    /// the file: for settings made anew from their file form, which holds neither.
    pub fn with_secrets_of(mut self, other: &Settings) -> Settings {
        self.navidrome.password = other.navidrome.password.clone();
        self.audiomuse.token = other.audiomuse.token.clone();
        self.kept = other.kept.clone();
        self.seen = other.seen.clone();
        self
    }
}

#[cfg(test)]
mod tests;
