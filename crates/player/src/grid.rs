//! A song's bar grid as kept on disk, one YAML file per song: the grid, or that there is
//! none worth trusting.

use std::path::Path;

use klang_navidrome::Song;
use klang_smartmix::SongBeats;

use crate::kept::Slot;
use crate::verdict::{self, Verdict};

/// Longer files (a mix of an hour) are not analysed: memory grows with the length.
const LONGEST_SECONDS: u32 = 20 * 60;

pub(crate) fn too_long(song: &Song) -> bool {
    song.duration_s > LONGEST_SECONDS
}

/// What was kept of song `id`, if anything.
pub(crate) fn read(dir: &Path, id: &str) -> Option<Verdict<SongBeats>> {
    Slot::of(dir, id).read()
}

/// Keeps `kept` for song `id`.
pub(crate) fn write(dir: &Path, id: &str, kept: &Verdict<SongBeats>) {
    Slot::of(dir, id).write(kept);
}

/// Decodes the whole file and analyses it. A decode failure is no verdict: it may be passing.
pub(crate) fn analyse(song: &Song, path: &Path) -> Result<Verdict<SongBeats>, String> {
    let all = klang_engine::whole_mono(path).map_err(|e| e.to_string())?;
    let beats = klang_smartmix::whole(&verdict::clip(all), verdict::tempo_tag(song));
    Ok(Verdict::of(beats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_and_a_verdict_are_read_back() {
        let dir = std::env::temp_dir().join(format!("klang-grid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let beats = Verdict::Beats(SongBeats {
            bpm: 120.,
            confidence: 0.9,
            downbeats: vec![0.5, 2.5],
            loudness_db: vec![-12., -14.],
        });
        let none = Verdict::Untrusted("no steady beat".into());

        write(&dir, "../a", &beats);
        write(&dir, "b", &none);
        let written = std::fs::read_to_string(dir.join("b.yaml")).unwrap();
        let kept = (read(&dir, "../a"), read(&dir, "b"), read(&dir, "c"));
        let files = std::fs::read_dir(&dir).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(written, "!untrusted no steady beat\n");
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
