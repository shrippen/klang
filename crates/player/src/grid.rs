//! A song's bar grid as kept on disk, one YAML file per song: the grid, or that there is
//! none worth trusting.

use std::path::Path;

use klang_navidrome::Song;
use klang_smartmix::{Heard, SongBeats};

use crate::kept::Slot;
use crate::verdict::{self, Verdict};

/// Longer files (a mix of an hour) are not analysed: memory grows with the length.
const LONGEST_SECONDS: u32 = 20 * 60;

pub(crate) fn too_long(song: &Song) -> bool {
    song.duration_s > LONGEST_SECONDS
}

/// Of the kept grids. It goes up when `klang_smartmix::whole` hears bars otherwise, or
/// what is kept means something else.
pub(crate) const VERSION: u32 = 6;

/// What was kept of song `id`, if anything.
pub(crate) fn read(dir: &Path, id: &str) -> Option<Verdict<SongBeats>> {
    Slot::of(dir, id).read().filter(is_whole)
}

/// A file cut off at a line's end still reads: a grid has one loudness for each downbeat.
fn is_whole(kept: &Verdict<SongBeats>) -> bool {
    match kept {
        Verdict::Beats(beats) | Verdict::Pulse(beats) => {
            beats.loudness_db.len() == beats.downbeats.len()
        }
        Verdict::Untrusted(_) => true,
    }
}

/// Keeps `kept` for song `id`.
pub(crate) fn write(dir: &Path, id: &str, kept: &Verdict<SongBeats>) {
    Slot::of(dir, id).write(kept);
}

/// Decodes the whole file and analyses it. A decode failure is no verdict: it may be passing.
pub(crate) fn analyse(song: &Song, path: &Path) -> Result<Verdict<SongBeats>, String> {
    let all = klang_engine::whole_mono(path).map_err(|e| e.to_string())?;
    let heard = klang_smartmix::heard(&verdict::clip(all), verdict::tempo_tag(song));
    Ok(match heard {
        Ok(Heard::Beats(beats)) => Verdict::Pulse(beats),
        Ok(Heard::Bars(beats)) => Verdict::Beats(beats),
        Err(why) => Verdict::Untrusted(why.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_and_a_verdict_are_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let beats = Verdict::Beats(SongBeats {
            bpm: 120.,
            confidence: 0.9,
            downbeats: vec![0.5, 2.5],
            loudness_db: vec![-12., -14.],
            doubted: Vec::new(),
            keys: Vec::new(),
        });
        let none = Verdict::Untrusted("no steady beat".into());

        write(dir.path(), "../a", &beats);
        write(dir.path(), "b", &none);
        let written = std::fs::read_to_string(dir.path().join("b.yaml")).unwrap();
        let kept = (
            read(dir.path(), "../a"),
            read(dir.path(), "b"),
            read(dir.path(), "c"),
        );
        let files = std::fs::read_dir(dir.path()).unwrap().count();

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

    /// Cut off anywhere before its keys: what is missing could be the doubted bars.
    #[test]
    fn a_grid_cut_off_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let beats = Verdict::Beats(SongBeats {
            bpm: 120.,
            confidence: 0.9,
            downbeats: vec![0.5, 2.5],
            loudness_db: vec![-12., -14.],
            doubted: vec![0, 1],
            keys: Vec::new(),
        });
        write(dir.path(), "s", &beats);
        let file = dir.path().join("s.yaml");
        let whole = std::fs::read_to_string(&file).unwrap();
        let keys = whole.find("keys:").unwrap();

        for (end, _) in whole[..keys].match_indices('\n') {
            std::fs::write(&file, &whole[..=end]).unwrap();
            assert_eq!(read(dir.path(), "s"), None, "{}", &whole[..=end]);
        }
    }
}
