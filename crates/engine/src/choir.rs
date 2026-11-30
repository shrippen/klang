//! Several tracks at once, each at its own level gliding where the caller sets it: songs
//! the wind carries past, two windows side by side. Every voice loops; a voice left out
//! fades and goes.
//!
//! ```text
//!  set([a 0.8, b 0.3])      a ━━━━━━━━━━━━━━━━━━━━━━━ 0.8
//!  …later set([a 0.8])      b ━━━━━━━━━━╲___________   fades over `fade_s`, then dropped
//! ```

use klang_dsp::db;

use crate::Voice;
use crate::deck::{Deck, Opener};

/// Voices at most; one more drops the quietest. Each costs a decode thread.
pub(crate) const MAX_VOICES: usize = 6;
/// Below this a voice that is leaving is gone.
const GONE: f32 = 1e-4;
/// A single voice this close to full level takes over as the single track; the step
/// left (under 0.01 dB) is not heard.
const SOLO: f32 = 0.999;
/// A level reaches about 95 % of its target after `fade_s`: e^-3 ≈ 0.05.
const SETTLE: f32 = 3.0;

struct Singer {
    deck: Deck,
    /// The level heard now, gliding toward `target`.
    now: f32,
    target: f32,
}

pub(crate) struct Choir {
    singers: Vec<Singer>,
    /// Voices that could not be decoded, until the render thread reports them.
    failed: Vec<(String, String)>,
    /// Share of the gap to the target closed per frame.
    glide: f32,
    opener: Opener,
}

impl Choir {
    pub(crate) fn new(opener: Opener) -> Choir {
        Choir {
            singers: Vec::new(),
            failed: Vec::new(),
            glide: 1.0,
            opener,
        }
    }

    /// Who sings how loud from now on, levels gliding over `fade_s`. A voice already
    /// singing keeps its place; a deck from `pool` (the track playing before) is taken
    /// over at its level; any other starts at `start_s`, from silence. Decks left in the
    /// pool fade out from their level: nothing breaks off.
    pub(crate) fn set(&mut self, voices: Vec<Voice>, fade_s: f32, pool: &mut Vec<(Deck, f32)>) {
        self.glide = (SETTLE / (fade_s.max(0.001) * self.opener.rate as f32)).min(1.0);
        for singer in &mut self.singers {
            singer.target = 0.0;
        }

        for voice in voices {
            let target = voice.gain.clamp(0.0, 1.0);
            if let Some(singer) = self
                .singers
                .iter_mut()
                .find(|s| s.deck.track.id == voice.track.id)
            {
                singer.target = target;
                continue;
            }
            let (deck, now) = match pool
                .iter()
                .position(|(deck, _)| deck.track.id == voice.track.id)
            {
                Some(index) => pool.swap_remove(index),
                // Silent from silence: nothing to open yet.
                None if target == 0.0 => continue,
                None => (self.opener.open(voice.track, voice.start_s.max(0.0)), 0.0),
            };
            self.singers.push(Singer { deck, now, target });
        }
        for (deck, now) in pool.drain(..) {
            self.singers.push(Singer {
                deck,
                now,
                target: 0.0,
            });
        }
        self.thin_out();
    }

    /// Over the cap, the voice heard least goes first (a new one, still silent, before a
    /// loud one fading out, which would break off); among equals the lower target.
    fn thin_out(&mut self) {
        while self.singers.len() > MAX_VOICES {
            let quietest = self
                .singers
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    (a.now, a.target)
                        .partial_cmp(&(b.now, b.target))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(index, _)| index);
            if let Some(index) = quietest {
                self.singers.swap_remove(index);
            }
        }
    }

    /// The voice heard most, as "the song playing" for the status.
    pub(crate) fn loudest(&self) -> Option<&Deck> {
        self.singers
            .iter()
            .max_by(|a, b| {
                a.now
                    .partial_cmp(&b.now)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|singer| &singer.deck)
    }

    /// Each voice with the level heard now: (track id, level).
    pub(crate) fn levels(&self) -> impl Iterator<Item = (&str, f32)> {
        self.singers
            .iter()
            .map(|s| (s.deck.track.id.as_str(), s.now))
    }

    /// Voices whose file could not be decoded since the last call: (track id, why).
    pub(crate) fn take_failed(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.failed)
    }

    /// The one voice left, alone and at full level: it can go on as a single track.
    pub(crate) fn soloist(&self) -> Option<&Deck> {
        match self.singers.as_slice() {
            [only] if only.target == 1.0 && only.now >= SOLO => Some(&only.deck),
            _ => None,
        }
    }

    /// The soloist's deck, taking it out of the choir.
    pub(crate) fn into_soloist(mut self) -> Option<Deck> {
        self.soloist()?;
        self.singers.pop().map(|singer| singer.deck)
    }

    /// each through `scratch`; voices faded out are dropped.
    pub(crate) fn fill(&mut self, out: &mut [f32], scratch: &mut [f32]) {
        for singer in &mut self.singers {
            if let Some(why) = singer.deck.failure() {
                self.failed.push((singer.deck.track.id.clone(), why));
                singer.target = 0.0;
                singer.now = 0.0;
                continue;
            }
            if singer.deck.finished() {
                singer.deck = self.opener.open(singer.deck.track.clone(), 0.0);
            }
            scratch.fill(0.0);
            singer.deck.read(1.0, scratch);

            let gain = db(singer.deck.track.gain_db);
            let frames = out.as_chunks_mut::<2>().0.iter_mut();
            for (frame, read) in frames.zip(scratch.as_chunks::<2>().0) {
                singer.now += (singer.target - singer.now) * self.glide;
                let level = singer.now * gain;
                frame[0] += read[0] * level;
                frame[1] += read[1] * level;
            }
        }
        self.singers.retain(|s| s.target > 0.0 || s.now > GONE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::Decoding;
    use crate::testwav::{RATE, tone_wav};

    /// Decks decode as they are read: no thread, no timing.
    const OFFLINE: Opener = Opener {
        rate: RATE,
        decoding: Decoding::Inline,
    };

    const BLOCK: usize = 512;

    fn voice(path: &std::path::Path, id: &str, gain: f32) -> Voice {
        Voice {
            track: crate::Track {
                id: id.into(),
                path: path.into(),
                gain_db: 0.0,
                length_s: None,
            },
            gain,
            start_s: 0.0,
        }
    }

    /// Renders `seconds` of the choir; the peak of the last block.
    fn run(choir: &mut Choir, seconds: f32) -> f32 {
        let mut out = vec![0.0; BLOCK * 2];
        let mut scratch = vec![0.0; BLOCK * 2];
        let blocks = (seconds * RATE as f32 / BLOCK as f32) as usize;
        for _ in 0..blocks {
            out.fill(0.0);
            choir.fill(&mut out, &mut scratch);
        }
        out.iter().fold(0.0, |peak: f32, s| peak.max(s.abs()))
    }

    #[test]
    fn voices_glide_in_and_a_voice_left_out_fades_and_goes() {
        let dir = crate::testwav::dir("choir");
        let a = tone_wav(&dir, "a", 3);
        let b = tone_wav(&dir, "b", 3);

        let mut choir = Choir::new(OFFLINE);
        choir.set(
            vec![voice(&a, "a", 1.0), voice(&b, "b", 0.5)],
            0.1,
            &mut Vec::new(),
        );
        run(&mut choir, 0.5);
        let levels: Vec<(String, f32)> =
            choir.levels().map(|(id, l)| (id.to_string(), l)).collect();
        assert_eq!(levels.len(), 2);
        assert!(
            levels
                .iter()
                .any(|(id, l)| id == "a" && (*l - 1.0).abs() < 0.01),
            "{levels:?}"
        );
        assert!(
            levels
                .iter()
                .any(|(id, l)| id == "b" && (*l - 0.5).abs() < 0.01),
            "{levels:?}"
        );

        choir.set(vec![voice(&a, "a", 1.0)], 0.1, &mut Vec::new());
        run(&mut choir, 0.5);
        let ids: Vec<&str> = choir.levels().map(|(id, _)| id).collect();
        assert_eq!(ids, ["a"]);
        assert_eq!(choir.loudest().map(|d| d.track.id.as_str()), Some("a"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn more_voices_than_the_cap_drop_the_quietest() {
        let dir = crate::testwav::dir("cap");
        let path = tone_wav(&dir, "t", 1);
        let voices: Vec<Voice> = (0..MAX_VOICES + 2)
            .map(|i| voice(&path, &format!("v{i}"), 0.1 * (i + 1) as f32))
            .collect();

        let mut choir = Choir::new(OFFLINE);
        choir.set(voices, 0.1, &mut Vec::new());
        let ids: Vec<String> = choir.levels().map(|(id, _)| id.to_string()).collect();
        assert_eq!(ids.len(), MAX_VOICES);
        assert!(
            !ids.contains(&"v0".to_string()) && !ids.contains(&"v1".to_string()),
            "{ids:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_deck_from_the_pool_keeps_its_level() {
        let dir = crate::testwav::dir("pool");
        let path = tone_wav(&dir, "p", 2);
        let deck = OFFLINE.open(voice(&path, "p", 1.0).track, 0.0);

        let mut choir = Choir::new(OFFLINE);
        let mut pool = vec![(deck, 1.0)];
        choir.set(vec![voice(&path, "p", 1.0)], 2.0, &mut pool);
        assert!(pool.is_empty());
        assert_eq!(choir.levels().next().map(|(_, l)| l), Some(1.0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_track_left_out_fades_instead_of_breaking_off() {
        // The song playing before the voices is not one of them: it must fade, not cut.
        let dir = crate::testwav::dir("leftout");
        let old = tone_wav(&dir, "old", 3);
        let new = tone_wav(&dir, "new", 3);
        let deck = OFFLINE.open(voice(&old, "old", 1.0).track, 0.0);

        let mut choir = Choir::new(OFFLINE);
        let mut pool = vec![(deck, 0.7)];
        choir.set(vec![voice(&new, "new", 1.0)], 1.0, &mut pool);
        let old_level = choir.levels().find(|(id, _)| *id == "old").map(|(_, l)| l);
        assert_eq!(old_level, Some(0.7), "the old song broke off");

        // The level falls exponentially: under -80 dB after about four fade times.
        run(&mut choir, 4.0);
        assert!(
            choir.levels().all(|(id, _)| id != "old"),
            "the old song never left"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_voice_at_nothing_opens_no_deck() {
        let dir = crate::testwav::dir("silent");
        let path = tone_wav(&dir, "s", 1);
        let mut choir = Choir::new(OFFLINE);
        choir.set(vec![voice(&path, "s", 0.0)], 0.5, &mut Vec::new());
        assert_eq!(choir.levels().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_voice_that_cannot_be_decoded_is_reported_and_dropped() {
        let dir = crate::testwav::dir("broken");
        let broken = dir.join("broken.wav");
        std::fs::write(&broken, b"not audio").unwrap();

        let mut choir = Choir::new(OFFLINE);
        choir.set(vec![voice(&broken, "broken", 1.0)], 0.1, &mut Vec::new());
        let mut failed = Vec::new();
        for _ in 0..50 {
            run(&mut choir, 0.02);
            failed.extend(choir.take_failed());
            if !failed.is_empty() {
                break;
            }
        }
        assert_eq!(failed.first().map(|(id, _)| id.as_str()), Some("broken"));
        assert_eq!(choir.levels().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn one_voice_left_at_full_level_is_a_soloist() {
        // Back to a single song: it takes over only once alone and at full level, no jump.
        let dir = crate::testwav::dir("solo");
        let a = tone_wav(&dir, "a", 3);
        let b = tone_wav(&dir, "b", 3);
        let mut choir = Choir::new(OFFLINE);
        choir.set(
            vec![voice(&a, "a", 0.85), voice(&b, "b", 0.4)],
            0.05,
            &mut Vec::new(),
        );
        run(&mut choir, 0.3);
        assert!(choir.soloist().is_none());

        choir.set(vec![voice(&a, "a", 1.0)], 0.2, &mut Vec::new());
        run(&mut choir, 1.0);
        assert!(
            choir.soloist().is_some(),
            "{:?}",
            choir.levels().collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn over_the_cap_a_loud_song_leaving_stays_to_fade() {
        let dir = crate::testwav::dir("capleave");
        let path = tone_wav(&dir, "t", 1);
        let playing = OFFLINE.open(voice(&path, "playing", 1.0).track, 0.0);
        let voices: Vec<Voice> = (0..MAX_VOICES)
            .map(|i| voice(&path, &format!("v{i}"), 0.5))
            .collect();

        let mut choir = Choir::new(OFFLINE);
        choir.set(voices, 1.0, &mut vec![(playing, 0.9)]);
        assert!(
            choir.levels().any(|(id, _)| id == "playing"),
            "the song playing broke off"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
