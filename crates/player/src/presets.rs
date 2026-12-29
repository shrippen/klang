//! Fetching the Milkdrop preset collection, on a thread of its own: needs no open player and
//! no library.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;

use klang_presets::Limits;
pub use klang_presets::{Failure as PresetFailure, Pack};

/// "Cream of the Crop" and the texture pack, each at one commit: what comes is what was looked
/// at when it was chosen.
const CREAM: &str = "https://codeload.github.com/projectM-visualizer/presets-cream-of-the-crop/zip/0180df21f5e0bd39b9060cc5de420ed2f1f9e509";
const TEXTURES: &str = "https://codeload.github.com/projectM-visualizer/presets-milkdrop-texture-pack/zip/6368812f27bc747b517218fbf89d21d59afce4d9";
/// What the two commits hold (`Pack::sha256`).
const CREAM_CONTENT: &str = "c4aa5af5b15c7e9b8ebf98cdc87b1462f5717658e988509fcf2e8945f3e16922";
const TEXTURES_CONTENT: &str = "7970def99125618fa0d2fd9bd54c446747468dc11c03f7d768e3937903b9003e";
/// Where Milkdrop looks for textures: beside the preset folder (`stage/milk.rs`).
const PRESETS_IN: &str = "presets";
const TEXTURES_IN: &str = "textures";
/// Bytes of both archives, for the progress: GitHub does not say before.
pub const PRESET_BYTES: u64 = 36_000_000;
/// About twice to four times what the two bring at these commits.
const LIMITS: Limits = Limits {
    archive: 128 * 1024 * 1024,
    file: 4 * 1024 * 1024,
    total: 512 * 1024 * 1024,
    entries: 30_000,
};

pub fn preset_packs() -> Vec<Pack> {
    vec![
        Pack {
            url: CREAM.into(),
            to: PRESETS_IN,
            sha256: CREAM_CONTENT.into(),
            // the collection's word on its licence comes along
            keep: &["milk", "md"],
        },
        Pack {
            url: TEXTURES.into(),
            to: TEXTURES_IN,
            sha256: TEXTURES_CONTENT.into(),
            keep: &["jpg", "jpeg", "png", "bmp", "tga", "dds", "md"],
        },
    ]
}

/// Where the collection goes, in the person's data.
pub fn preset_home() -> PathBuf {
    crate::settings::data_dir().join("milkdrop")
}

/// The folder to choose in a collection at `home`.
pub fn preset_folder(home: &std::path::Path) -> PathBuf {
    home.join(PRESETS_IN)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetState {
    Running,
    /// Asked to stop, not stopped yet.
    Stopping,
    Ended(Result<(), PresetFailure>),
}

/// One fetch under way. Dropped, it stops.
pub struct PresetFetch {
    got: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    end: Arc<OnceLock<Result<(), PresetFailure>>>,
}

impl PresetFetch {
    /// Fetches `packs` into `home`, which is replaced only once all is there.
    pub fn start(packs: Vec<Pack>, home: PathBuf) -> PresetFetch {
        let fetch = PresetFetch {
            got: Arc::default(),
            stop: Arc::default(),
            end: Arc::default(),
        };
        let (got, stop, end) = (fetch.got.clone(), fetch.stop.clone(), fetch.end.clone());
        thread::spawn(move || {
            let mut tell = |bytes| got.store(bytes, Ordering::Relaxed);
            let done = klang_presets::fetch(&packs, &home, LIMITS, &stop, &mut tell);
            // a stop that broke a waiting connection is still a stop
            let done = done.map_err(|why| match stop.load(Ordering::Relaxed) {
                true => PresetFailure::Stopped,
                false => why,
            });
            if let Err(why) = done {
                log::warn!("the presets have not come: {why:?}");
            }
            let _ = end.set(done);
        });
        fetch
    }

    /// Bytes arrived so far.
    pub fn got(&self) -> u64 {
        self.got.load(Ordering::Relaxed)
    }

    pub fn state(&self) -> PresetState {
        match self.end.get() {
            Some(end) => PresetState::Ended(*end),
            None if self.stop.load(Ordering::Relaxed) => PresetState::Stopping,
            None => PresetState::Running,
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for PresetFetch {
    fn drop(&mut self) {
        self.stop();
    }
}
