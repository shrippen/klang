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
use crate::deck::Deck;

/// Voices at most; one more drops the quietest. Each costs a decode thread.
pub(crate) const MAX_VOICES: usize = 6;
/// Below this a voice that is leaving is gone.
const GONE: f32 = 1e-4;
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
    /// Share of the gap to the target closed per frame.
    glide: f32,
    rate: u32,
}

impl Choir {
    pub(crate) fn new(rate: u32) -> Choir {
        Choir {
            singers: Vec::new(),
            glide: 1.0,
            rate,
        }
    }

    /// Who sings how loud from now on, levels gliding over `fade_s`. A voice already
    /// singing keeps its place; a deck from `pool` (the track playing before) is taken
    /// over at its level; any other starts at `start_s`, from silence.
    pub(crate) fn set(&mut self, voices: Vec<Voice>, fade_s: f32, pool: &mut Vec<(Deck, f32)>) {
        self.glide = (SETTLE / (fade_s.max(0.001) * self.rate as f32)).min(1.0);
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
                None => (
                    Deck::open(voice.track, self.rate, voice.start_s.max(0.0)),
                    0.0,
                ),
            };
            self.singers.push(Singer { deck, now, target });
        }
        self.thin_out();
    }

    /// Over the cap, the quietest leaving voices go first, then the quietest at all.
    fn thin_out(&mut self) {
        while self.singers.len() > MAX_VOICES {
            let quietest = self
                .singers
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    (a.target, a.now)
                        .partial_cmp(&(b.target, b.now))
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

    /// The decks with their levels, for a single track to carry on from.
    pub(crate) fn into_decks(self) -> Vec<(Deck, f32)> {
        self.singers.into_iter().map(|s| (s.deck, s.now)).collect()
    }

    /// Mixes every voice into `out` (interleaved stereo, zeroed by the caller), reading
    /// each through `scratch`; voices faded out are dropped.
    pub(crate) fn fill(&mut self, out: &mut [f32], scratch: &mut [f32]) {
        for singer in &mut self.singers {
            if singer.deck.finished() {
                singer.deck = Deck::open(singer.deck.track.clone(), self.rate, 0.0);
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
    use crate::testwav::{RATE, tone_wav};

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
            // The decoder runs on its own thread; give it time like the output would.
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        out.iter().fold(0.0, |peak: f32, s| peak.max(s.abs()))
    }

    #[test]
    fn voices_glide_in_and_a_voice_left_out_fades_and_goes() {
        let dir = crate::testwav::dir("choir");
        let a = tone_wav(&dir, "a", 3);
        let b = tone_wav(&dir, "b", 3);

        let mut choir = Choir::new(RATE);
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

        let mut choir = Choir::new(RATE);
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
        let deck = Deck::open(voice(&path, "p", 1.0).track, RATE, 0.0);

        let mut choir = Choir::new(RATE);
        let mut pool = vec![(deck, 1.0)];
        choir.set(vec![voice(&path, "p", 1.0)], 2.0, &mut pool);
        assert!(pool.is_empty());
        assert_eq!(choir.levels().next().map(|(_, l)| l), Some(1.0));
        let _ = std::fs::remove_dir_all(dir);
    }
}
