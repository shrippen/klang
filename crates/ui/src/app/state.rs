//! What `KlangApp` holds: a slot per property, the value it has before anything is
//! loaded, and the link to the service. What a page may use is listed in `app.rs`.

use cxx_qt_lib::{QString, QUrl};

use super::{samples, wired};
use crate::link::Link;
use crate::memory;

/// What was heard and added lately before it is loaded.
const NO_LATELY: &str = r#"{"heard":[],"added":[]}"#;
/// No words loaded yet.
const NO_LYRICS: &str = r#"{"id":"","lines":[]}"#;
/// Nothing looked back on yet.
const NO_HEARD: &str =
    r#"{"first":null,"before":null,"songCount":0,"songs":[],"artists":[],"hours":[]}"#;
/// No day of the history loaded yet.
const NO_DIARY: &str = r#"{"days":[],"missing":null}"#;
/// No notes on an album loaded yet.
const NO_NOTES: &str = r#"{"id":"","notes":""}"#;
/// No waveform loaded yet.
const NO_WAVE: &str = r#"{"id":"","points":[]}"#;
/// No waveform in bands loaded yet.
const NO_FINE: &str = r#"{"id":"","rate":0,"low":"","mid":"","high":""}"#;
/// No bar grid loaded yet.
const NO_GRID: &str = r#"{"id":"","bpm":0,"bars":[],"loudness":[]}"#;
/// No stations of a place loaded yet.
const NO_PLACE: &str = r#"{"id":"","stations":[]}"#;
/// Nothing searched yet.
const NO_HITS: &str = r#"{"text":"","places":[],"stations":[]}"#;
const NO_HEADPHONES: &str = r#"{"text":"","hits":[]}"#;
/// The queue before the player is open.
const NO_QUEUE: &str = r#"{"playing":null,"waits":null,"entries":[]}"#;

pub struct KlangAppRust {
    pub(super) status: QString,
    pub(super) queue: QString,
    pub(super) begun: QString,
    pub(super) level: f64,
    pub(super) low: f64,
    pub(super) mid: f64,
    pub(super) high: f64,
    pub(super) beats: i32,
    pub(super) head_yaw: f64,
    pub(super) spectrum: QString,
    pub(super) samples: QString,
    pub(super) watchers: samples::Watchers,
    pub(super) catalog: QString,
    pub(super) shelf: QString,
    pub(super) history: QString,
    pub(super) described: QString,
    pub(super) found: QString,
    pub(super) way: QString,
    pub(super) albums: QString,
    pub(super) artist: QString,
    pub(super) genres: QString,
    pub(super) outputs: QString,
    pub(super) playlists: QString,
    pub(super) playlist: QString,
    pub(super) suggestions: QString,
    pub(super) rules: QString,
    pub(super) picks: QString,
    pub(super) lately: QString,
    pub(super) later: QString,
    pub(super) later_ids: QString,
    pub(super) unheard: QString,
    pub(super) heard: QString,
    pub(super) on_day: QString,
    pub(super) diary: QString,
    pub(super) lyrics: QString,
    pub(super) wave: QString,
    pub(super) wave_fine: QString,
    pub(super) grid: QString,
    pub(super) album_notes: QString,
    pub(super) stations: QString,
    pub(super) radios: QString,
    pub(super) places: QString,
    pub(super) place: QString,
    pub(super) place_hits: QString,
    pub(super) headphones: QString,
    pub(super) kept: QString,
    pub(super) marks: QString,
    pub(super) trouble: QString,
    pub(super) ready: bool,
    pub(super) muse: bool,
    pub(super) demo_build: bool,
    pub(super) memory_file: QUrl,
    pub(super) settings: QString,
    pub(super) connection: QString,
    pub(super) presets: QString,
    pub(super) link: Link,
}

impl Default for KlangAppRust {
    fn default() -> Self {
        let mut link = wired::open();
        let settings = wired::settings(&mut link);
        Self {
            status: QString::from("{}"),
            queue: QString::from(NO_QUEUE),
            begun: QString::from("[]"),
            level: 0.0,
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            beats: 0,
            head_yaw: 0.0,
            spectrum: QString::from("[]"),
            samples: QString::from(samples::NO_SAMPLES),
            watchers: samples::Watchers::default(),
            catalog: QString::from("[]"),
            shelf: QString::from("[]"),
            history: QString::from("[]"),
            described: QString::from("[]"),
            found: QString::from(r#"{"songs":[],"albums":[],"artists":[]}"#),
            way: QString::from(r#"{"songs":[],"same":false}"#),
            albums: QString::from("[]"),
            artist: QString::from(r#"{"albums":[],"similar":[],"top":[]}"#),
            genres: QString::from("[]"),
            outputs: QString::from("[]"),
            playlists: QString::from("[]"),
            playlist: QString::from(r#"{"songs":[]}"#),
            suggestions: QString::from(r#"{"id":"","songs":[]}"#),
            rules: QString::from("{}"),
            picks: QString::from("[]"),
            lately: QString::from(NO_LATELY),
            later: QString::from("[]"),
            later_ids: QString::from("[]"),
            unheard: QString::from("[]"),
            heard: QString::from(NO_HEARD),
            on_day: QString::from(r#"{"days":[],"partial":false}"#),
            diary: QString::from(NO_DIARY),
            lyrics: QString::from(NO_LYRICS),
            wave: QString::from(NO_WAVE),
            wave_fine: QString::from(NO_FINE),
            grid: QString::from(NO_GRID),
            album_notes: QString::from(NO_NOTES),
            stations: QString::from("[]"),
            radios: QString::from("[]"),
            places: QString::from("[]"),
            place: QString::from(NO_PLACE),
            place_hits: QString::from(NO_HITS),
            headphones: QString::from(NO_HEADPHONES),
            kept: QString::from("[]"),
            marks: QString::from("{}"),
            trouble: QString::default(),
            ready: false,
            muse: false,
            demo_build: cfg!(feature = "demo"),
            memory_file: memory_file(),
            settings: QString::from(&settings),
            connection: QString::from("{}"),
            presets: QString::from("{}"),
            link,
        }
    }
}

fn memory_file() -> QUrl {
    let file = memory::own(wired::world());
    QUrl::from_local_file(&QString::from(&*file.to_string_lossy()))
}
