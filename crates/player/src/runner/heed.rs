//! When the listener's head is followed, and by what: only where it is heard, and with a
//! camera only while music plays.
//!
//! ```text
//!  settings, engine ─▶ Heeding ─ starts, ends ─▶ Tracker ── head, 30 a second ──▶ engine
//! ```

use std::time::{Duration, Instant};

use klang_dsp::{Head, Hearing, Layout};
use klang_engine::{Listener, Status as EngineStatus};
use klang_head::{Tracker, Turn};

use crate::HeadState;
use crate::settings::{HeadTracking, Settings};

/// How long the camera stays on after the music: a pause to talk to someone, or the moment
/// between two songs, does not switch it off and on.
const LINGER: Duration = Duration::from_secs(10);

/// Whether the music stays in the room while the head turns.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeadStatus {
    pub heed: Heed,
    /// The cameras to choose from; known once one was looked for.
    pub cameras: Vec<String>,
}

impl HeadStatus {
    /// The camera is on, or about to be.
    pub fn films(&self) -> bool {
        matches!(
            self.heed,
            Heed::Follows(HeadState::Opening | HeadState::Seen(_) | HeadState::Lost)
        )
    }
}

/// What becomes of the listener's head.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Heed {
    /// The settings do not ask for it.
    #[default]
    Off,
    /// Only headphones, in stereo at 44.1 or 48 kHz, can hold the music in the room.
    Unheard,
    /// Nothing plays: the camera is off.
    Rests,
    /// The source is at work.
    Follows(HeadState),
}

pub(super) struct Heeding {
    listener: Listener,
    /// The tracker at work, and what it was started for.
    tracker: Option<(HeadTracking, Tracker)>,
    /// Where the front was as the last tracker ended, and what that was started for.
    front: Option<(HeadTracking, Turn)>,
    /// Whether the engine holds the music in the room.
    room: bool,
    /// When music was last heard.
    heard: Option<Instant>,
    /// Without a tracker.
    idle: Heed,
    cameras: Vec<String>,
}

/// What the settings and the engine ask for.
#[derive(Debug, PartialEq)]
enum Wanted {
    Off,
    Unheard,
    /// The music is held in the room; whether it plays.
    Room {
        plays: bool,
    },
}

fn wanted(settings: &Settings, engine: &EngineStatus) -> Wanted {
    let heard = settings.dsp.hearing == Hearing::Headphones
        && engine.binaural
        && engine.layout == Layout::Stereo;
    match (settings.head.follow, heard) {
        (false, _) => Wanted::Off,
        (true, false) => Wanted::Unheard,
        // Without an output, or while a stream has nothing, nothing is to be heard.
        (true, true) => Wanted::Room {
            plays: engine.playing.is_some()
                && !engine.paused
                && !engine.waiting
                && engine.output.is_some(),
        },
    }
}

impl Heeding {
    pub(super) fn new(listener: Listener) -> Heeding {
        Heeding {
            listener,
            tracker: None,
            front: None,
            room: false,
            heard: None,
            idle: Heed::Off,
            cameras: Vec::new(),
        }
    }

    /// Starts and ends the tracker as things stand at `now`.
    pub(super) fn tick(&mut self, settings: &Settings, engine: &EngineStatus, now: Instant) {
        let plays = match wanted(settings, engine) {
            Wanted::Room { plays } => plays,
            Wanted::Off => {
                self.leave(Heed::Off);
                self.front = None;
                return;
            }
            Wanted::Unheard => return self.leave(Heed::Unheard),
        };
        if !self.room {
            self.room = true;
            self.listener.turn(Some(Head::default()));
        }

        if plays {
            self.heard = Some(now);
        }
        let lingers = self.heard.is_some_and(|heard| now - heard < LINGER);
        if !lingers {
            self.idle = Heed::Rests;
            if self.end() {
                self.listener.turn(Some(Head::default()));
            }
            return;
        }
        self.start(&settings.head);
    }

    pub(super) fn centre(&self) {
        if let Some((_, tracker)) = &self.tracker {
            tracker.centre();
        }
    }

    pub(super) fn status(&mut self) -> HeadStatus {
        let heed = match &self.tracker {
            Some((_, tracker)) => {
                let cameras = tracker.cameras();
                if !cameras.is_empty() {
                    self.cameras = cameras;
                }
                Heed::Follows(tracker.state())
            }
            None => self.idle.clone(),
        };
        HeadStatus {
            heed,
            cameras: self.cameras.clone(),
        }
    }

    fn start(&mut self, asked: &HeadTracking) {
        if self.tracker.as_ref().is_some_and(|(of, _)| of == asked) {
            return;
        }
        self.end();
        let front = self.front_for(asked);
        let listener = self.listener.clone();
        let tracker = Tracker::start(asked.source, asked.camera.clone(), front, move |head| {
            listener.turn(Some(head))
        });
        self.tracker = Some((asked.clone(), tracker));
    }

    /// Where the front was the last time, seen by the same camera: another one stands elsewhere.
    fn front_for(&self, asked: &HeadTracking) -> Option<Turn> {
        let (of, front) = self.front.as_ref()?;
        (of == asked).then_some(*front)
    }

    /// Whether there was a tracker to end.
    fn end(&mut self) -> bool {
        let Some((of, tracker)) = self.tracker.take() else {
            return false;
        };
        self.front = tracker.front().map(|front| (of, front));
        true
    }

    /// The music is flat again.
    fn leave(&mut self, idle: Heed) {
        self.idle = idle;
        self.end();
        self.heard = None;
        if self.room {
            self.room = false;
            self.listener.turn(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use klang_engine::{Format, Held, Opened, Sharing};

    use super::*;

    fn asked() -> Settings {
        let mut settings = Settings::default();
        settings.head.follow = true;
        settings.dsp.hearing = Hearing::Headphones;
        settings
    }

    fn speaker() -> Opened {
        Opened {
            id: "alsa:null".into(),
            held: Held::Asked,
            sharing: Sharing::Shared,
            rate: 48_000,
            format: Format::F32,
        }
    }

    fn playing() -> EngineStatus {
        EngineStatus {
            playing: Some("a".into()),
            binaural: true,
            output: Some(speaker()),
            ..EngineStatus::default()
        }
    }

    #[test]
    fn nothing_is_followed_unasked() {
        let mut settings = asked();
        settings.head = HeadTracking::default();
        assert_eq!(wanted(&settings, &playing()), Wanted::Off);
        assert_eq!(wanted(&asked(), &playing()), Wanted::Room { plays: true });
    }

    #[test]
    fn a_head_is_followed_only_where_it_is_heard() {
        let mut speakers = asked();
        speakers.dsp.hearing = Hearing::Speakers;
        assert_eq!(wanted(&speakers, &playing()), Wanted::Unheard);

        let high_rate = EngineStatus {
            binaural: false,
            ..playing()
        };
        let surround = EngineStatus {
            layout: Layout::Surround51,
            ..playing()
        };
        assert_eq!(wanted(&asked(), &high_rate), Wanted::Unheard);
        assert_eq!(wanted(&asked(), &surround), Wanted::Unheard);
    }

    #[test]
    fn the_camera_rests_where_nothing_is_to_be_heard() {
        let no_output = EngineStatus {
            output: None,
            ..playing()
        };
        let starved = EngineStatus {
            waiting: true,
            ..playing()
        };
        for status in [no_output, starved] {
            assert_eq!(wanted(&asked(), &status), Wanted::Room { plays: false });
        }
    }

    /// Ends as a tracker for `asked` does, with the front there.
    fn once_followed(asked: &HeadTracking) -> Heeding {
        let engine = klang_engine::Engine::offline(Default::default(), 48_000);
        let mut heeding = Heeding::new(engine.listener());
        heeding.front = Some((asked.clone(), Turn::NONE));
        heeding
    }

    #[test]
    fn the_front_outlives_a_song_that_cannot_be_held() {
        let settings = asked();
        let mut heeding = once_followed(&settings.head);
        let high_rate = EngineStatus {
            binaural: false,
            ..playing()
        };
        heeding.tick(&settings, &high_rate, Instant::now());
        assert_eq!(heeding.front_for(&settings.head), Some(Turn::NONE));
        // Switched off, it is forgotten.
        heeding.tick(&Settings::default(), &playing(), Instant::now());
        assert_eq!(heeding.front_for(&settings.head), None);
    }

    #[test]
    fn another_camera_has_another_front() {
        let first = asked().head;
        let heeding = once_followed(&first);
        let other = HeadTracking {
            camera: Some("B".into()),
            ..first.clone()
        };
        assert_eq!(heeding.front_for(&first), Some(Turn::NONE));
        assert_eq!(heeding.front_for(&other), None);
    }

    /// No camera is asked for in silence, so this test opens none.
    #[test]
    fn in_silence_the_camera_is_off() {
        let engine = klang_engine::Engine::offline(Default::default(), 48_000);
        let mut heeding = Heeding::new(engine.listener());
        let paused = EngineStatus {
            paused: true,
            ..playing()
        };
        for status in [
            &paused,
            &EngineStatus {
                playing: None,
                ..playing()
            },
        ] {
            heeding.tick(&asked(), status, Instant::now());
            assert_eq!(heeding.status().heed, Heed::Rests);
            assert!(heeding.tracker.is_none());
        }
        heeding.tick(&Settings::default(), &playing(), Instant::now());
        assert_eq!(heeding.status().heed, Heed::Off);
    }
}
