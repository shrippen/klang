//! A song's bar grid as kept on disk, one YAML file per song: the grid, or that there is
//! none worth trusting.

use std::path::{Path, PathBuf};

use klang_navidrome::Song;
use klang_smartmix::{Clip, SongBeats};
use serde::{Deserialize, Serialize};

/// Longer files (a mix of an hour) are not analysed: memory grows with the length.
const LONGEST_SECONDS: u32 = 20 * 60;

/// What the analysis said of one song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kept {
    Beats(SongBeats),
    Untrusted(String),
}

impl Kept {
    pub(crate) fn beats(self) -> Option<SongBeats> {
        match self {
            Kept::Beats(beats) => Some(beats),
            Kept::Untrusted(_) => None,
        }
    }
}

pub(crate) fn too_long(song: &Song) -> bool {
    song.duration_s > LONGEST_SECONDS
}

/// The file of song `id`.
fn file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{}.yaml", crate::names::safe(id)))
}

/// What was kept of song `id`, if anything.
pub(crate) fn read(dir: &Path, id: &str) -> Option<Kept> {
    let text = std::fs::read_to_string(file(dir, id)).ok()?;
    serde_norway::from_str(&text).ok()
}

/// Keeps `kept` for song `id`; without the folder it is just not kept.
pub(crate) fn write(dir: &Path, id: &str, kept: &Kept) {
    if let Ok(text) = serde_norway::to_string(kept) {
        let _ = std::fs::write(file(dir, id), text);
    }
}

/// Decodes the whole file and analyses it. A decode failure is no verdict: it may be passing.
pub(crate) fn analyse(song: &Song, path: &Path) -> Result<Kept, String> {
    let all = klang_engine::whole_mono(path).map_err(|e| e.to_string())?;
    let clip = Clip {
        mono: all.mono,
        rate: all.rate,
        start: all.start,
    };
    let tag = song.bpm.filter(|bpm| *bpm > 0).map(|bpm| bpm as f32);

    Ok(match klang_smartmix::whole(&clip, tag) {
        Ok(beats) => Kept::Beats(beats),
        Err(why) => Kept::Untrusted(why.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_and_a_verdict_are_read_back() {
        let dir = std::env::temp_dir().join(format!("klang-grid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let beats = Kept::Beats(SongBeats {
            bpm: 120.,
            confidence: 0.9,
            downbeats: vec![0.5, 2.5],
            loudness_db: vec![-12., -14.],
        });
        let none = Kept::Untrusted("no steady beat".into());

        write(&dir, "../a", &beats);
        write(&dir, "b", &none);
        let kept = (read(&dir, "../a"), read(&dir, "b"), read(&dir, "c"));
        let files = std::fs::read_dir(&dir).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(kept, (Some(beats), Some(none), None));
        assert_eq!(files, 2, "both ids stayed in the folder");
    }

    #[test]
    fn an_hour_long_file_is_left_alone() {
        let song = |duration_s| Song {
            duration_s,
            ..Song::default()
        };
        assert!(too_long(&song(3_600)));
        assert!(!too_long(&song(300)));
    }
}
