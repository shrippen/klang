//! A song's waveforms: the plain one and the one in three bands, both from one decoding.
//!
//! ```text
//!  waveform()  ─ turn of the song ─▶ decode ─┬▶ waves-1/  (kept)
//!                                            └▶ bands in memory (`spare`)
//!  fine_wave() ─ waveform() first ─ turn ─▶ spare, else decode ─▶ bands-1/ (trimmed)
//! ```

use std::path::Path;

use klang_dsp::waveform::BANDS;
use klang_engine::Bands;
use klang_navidrome::Song;
use klang_smartmix::SongBeats;

use super::{Error, Library};
use crate::cache::AudioCache;
use crate::grid;
use crate::names::safe;
use crate::verdict::Verdict;
use crate::waveform::{self, FineWave};

/// Songs whose bands are held in memory: the one heard, the next and a few just passed.
const SPARE_BANDS: usize = 4;
/// As `kept::Slot` names its files.
const WAVE_SUFFIX: &str = "yaml";

type Decoded = (Vec<f32>, Option<[Vec<f32>; BANDS]>);

impl Library {
    /// The bar grid of `song`, `None` when there is none worth trusting. That verdict and a
    /// grid are kept on disk; else the whole file is fetched as for `waveform` and analysed.
    /// Blocking.
    pub fn grid(&self, song: &Song) -> Result<Option<SongBeats>, Error> {
        if grid::too_long(song) {
            return Ok(None);
        }
        let read = || grid::read(&self.grids, &song.id).map(|kept| kept.result().ok());
        // Asked by the display and the skip at once, one analyses and the other reads.
        kept_or(&self.grid_files, &song.id, read, || {
            let path = self.fetch(song)?;
            let kept = grid::analyse(song, &path).map_err(Error::Cache)?;
            grid::write(&self.grids, &song.id, &kept);
            Ok(kept.result().ok())
        })
    }

    /// The beats of `song` where [`Library::grid`] found them sure but not which is a
    /// bar's first; only of what is kept already.
    pub(crate) fn pulse(&self, song: &Song) -> Option<SongBeats> {
        match grid::read(&self.grids, &song.id)? {
            Verdict::Pulse(beats) => Some(beats),
            Verdict::Beats(_) | Verdict::Untrusted(_) => None,
        }
    }

    /// The loudness of `song` over its length, `waveform::POINTS` values from 0 to 1. Kept
    /// on disk; else the whole file is fetched (a download that runs is joined, not made
    /// twice) and analysed. Blocking.
    pub fn waveform(&self, song: &Song) -> Result<Vec<f32>, Error> {
        let read = || waveform::read(&self.waves, &song.id);
        kept_or(&self.wave_files, &song.id, read, || {
            let path = self.fetch(song)?;
            let (points, bands) = self.decode(song, &path)?;
            if let Some(bands) = bands {
                self.spare(&song.id, bands);
            }
            Ok(points)
        })
    }

    /// The waveform of `song` in three bands, kept and made as [`Library::waveform`]; `None`
    /// for a file too long to show so finely (as for the bar grid). Only this asks for the
    /// bands to be kept, and it keeps the plain waveform along: one decoding for both.
    pub fn fine_wave(&self, song: &Song) -> Result<Option<FineWave>, Error> {
        if grid::too_long(song) {
            return Ok(None);
        }
        if let Some(fine) = waveform::read_fine(&self.bands, &song.id) {
            self.used(&song.id);
            return Ok(Some(fine));
        }
        // First the turn of the plain one: who decodes for it right now leaves the bands.
        self.waveform(song)?;

        let read = || waveform::read_fine(&self.bands, &song.id);
        let fine = kept_or(&self.band_files, &song.id, read, || {
            let bands = match self.take_spare(&song.id) {
                Some(bands) => bands,
                None => self.measure(song)?,
            };
            Ok(waveform::write_fine(&self.bands, &song.id, &bands))
        })?;
        Ok(Some(fine))
    }

    /// Its fine waveform counts as the newest now: trimming takes others first. `get` does
    /// that for a file that is there, and makes none here.
    fn used(&self, id: &str) {
        let _ = self.band_files.get(&safe(id), WAVE_SUFFIX, |_| Err(()));
    }

    /// The bands of a song whose plain waveform was kept before.
    fn measure(&self, song: &Song) -> Result<[Vec<f32>; BANDS], Error> {
        let path = self.fetch(song)?;
        let (_, bands) = self.decode(song, &path)?;
        bands.ok_or_else(|| Error::Cache("too long for a fine waveform".into()))
    }

    /// Decodes `path`: the waveform is kept, the bands handed back where the song is not
    /// too long for them.
    fn decode(&self, song: &Song, path: &Path) -> Result<Decoded, Error> {
        let long = grid::too_long(song);
        let wanted = match long {
            true => Bands::Skip,
            false => Bands::Measure,
        };
        let wave = klang_engine::waveforms(path, waveform::POINTS, wanted)
            .map_err(|why| Error::Cache(why.to_string()))?;
        let points = waveform::write(&self.waves, &song.id, &wave.points);
        Ok((points, (!long).then_some(wave.bands)))
    }

    fn spare(&self, id: &str, bands: [Vec<f32>; BANDS]) {
        let mut spare = self.spare.lock().unwrap_or_else(|e| e.into_inner());
        spare.retain(|(kept, _)| kept != id);
        spare.push_back((id.to_string(), bands));
        if spare.len() > SPARE_BANDS {
            spare.pop_front();
        }
    }

    fn take_spare(&self, id: &str) -> Option<[Vec<f32>; BANDS]> {
        let mut spare = self.spare.lock().unwrap_or_else(|e| e.into_inner());
        let at = spare.iter().position(|(kept, _)| kept == id)?;
        spare.remove(at).map(|(_, bands)| bands)
    }
}

/// What `read` finds kept for `id`; else what `make` makes and keeps, in the song's turn.
/// A kept file that does not read is made anew.
fn kept_or<T>(
    files: &AudioCache,
    id: &str,
    read: impl Fn() -> Option<T>,
    make: impl Fn() -> Result<T, Error>,
) -> Result<T, Error> {
    if let Some(kept) = read() {
        return Ok(kept);
    }
    let key = safe(id);
    for _ in 0..2 {
        let mut made = None;
        files.get(&key, WAVE_SUFFIX, |_| {
            made = Some(make()?);
            Ok::<(), Error>(())
        })?;
        if let Some(value) = made.or_else(&read) {
            return Ok(value);
        }
        files.forget(&key);
    }
    Err(Error::Cache("a kept waveform cannot be read".into()))
}
