//! What plays, told to the server for its "now playing" list (`playbackReport`), where it
//! takes that. Only changes are told: song, pause, stop, speed, and a place the server
//! cannot work out by itself (a seek, a stall). A thread of its own sends, so music never
//! waits; of what piles up only the latest goes.
//!
//! ```text
//!  status at each tick ─▶ Seen ─▶ Told::news ─▶ channel ─▶ library.report_playback
//! ```

use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use klang_navidrome::{PlayState, Playback};

use crate::library::Library;
use crate::serverqueue;
use crate::{Status, Tempo};

/// A place this far off what the server works out is told.
const SLACK_S: f64 = 3.0;
/// No song for this long is a stop: the next one is not just being lined up.
const GAP: Duration = Duration::from_secs(5);
/// How long closing waits for the last word at most.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// What the status says about the queue's song.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Song(Playback),
    /// Stopped, or other music: a mode, a station.
    Silent,
    /// No song is there just now.
    Between,
}

impl Seen {
    /// `loaded`: the engine has the source; a song still coming has no place yet.
    fn of(status: &Status, loaded: bool) -> Seen {
        let other = status.scene || status.ambience.is_some() || status.on_air.is_some();
        if other || status.queue.waits().is_some() {
            return Seen::Silent;
        }
        let Some(song) = status.song.as_ref().filter(|_| loaded) else {
            return Seen::Between;
        };
        let state = match status.paused {
            true => PlayState::Paused,
            false => PlayState::Playing,
        };
        Seen::Song(Playback {
            id: song.id.clone(),
            state,
            position_s: status.position_s,
            rate: status.tempo.map_or(1.0, Tempo::ratio),
        })
    }
}

/// What the server was last told, and when.
#[derive(Default)]
struct Told {
    last: Option<(Playback, Instant)>,
    /// Since when there is no song.
    gap: Option<Instant>,
}

impl Told {
    /// What the server does not know yet.
    fn news(&mut self, seen: Seen, now: Instant) -> Option<Playback> {
        let playback = match seen {
            Seen::Song(playback) => playback,
            Seen::Silent => return self.stop(now),
            Seen::Between => {
                let since = *self.gap.get_or_insert(now);
                // A paused song may leave the engine: that is no stop.
                let paused =
                    matches!(&self.last, Some((last, _)) if last.state == PlayState::Paused);
                let over = !paused && now.duration_since(since) >= GAP;
                return over.then(|| self.stop(now)).flatten();
            }
        };
        self.gap = None;
        let known = self.last.as_ref().is_some_and(|(last, at)| {
            let same = last.id == playback.id
                && last.state == playback.state
                && last.rate == playback.rate;
            same && (playback.position_s - worked_out(last, *at, now)).abs() <= SLACK_S
        });
        if known {
            return None;
        }
        self.last = Some((playback.clone(), now));
        Some(playback)
    }

    /// The end of what was told, once.
    fn stop(&mut self, now: Instant) -> Option<Playback> {
        let (last, at) = self.last.take()?;
        Some(Playback {
            position_s: worked_out(&last, at, now),
            state: PlayState::Stopped,
            ..last
        })
    }
}

/// Where the server takes the song to be by now.
fn worked_out(last: &Playback, at: Instant, now: Instant) -> f64 {
    let gone = match last.state {
        PlayState::Playing => now.duration_since(at).as_secs_f64() * last.rate,
        PlayState::Paused | PlayState::Stopped => 0.0,
    };
    last.position_s + gone
}

pub(super) struct Reports {
    told: Told,
    send: Sender<Playback>,
    /// Closes when the thread ended.
    ended: Receiver<()>,
}

impl Reports {
    pub(super) fn new(library: Library) -> Reports {
        let (send, take) = crossbeam_channel::unbounded();
        let (ending, ended) = crossbeam_channel::bounded(0);
        thread::Builder::new()
            .name("klang-report".into())
            .spawn(move || {
                sender(&take, &library, &serverqueue::device());
                drop::<Sender<()>>(ending);
            })
            .expect("the report thread starts");

        Reports {
            told: Told::default(),
            send,
            ended,
        }
    }

    /// Takes in how things stand.
    pub(super) fn note(&mut self, status: &Status, loaded: bool) {
        if let Some(playback) = self.told.news(Seen::of(status, loaded), Instant::now()) {
            let _ = self.send.send(playback);
        }
    }

    /// The player ends: the server hears of the stop, if it answers soon.
    pub(super) fn close(&mut self) {
        if let Some(playback) = self.told.stop(Instant::now()) {
            let _ = self.send.send(playback);
        }
        // No more to come: the thread sends what it has and ends.
        self.send = crossbeam_channel::unbounded().0;
        let _ = self.ended.recv_timeout(CLOSE_WAIT);
    }
}

/// Sends until the player ends. A failure is one line in the log until the next success.
fn sender(take: &Receiver<Playback>, library: &Library, device: &str) {
    let mut failing = false;
    while let Ok(mut playback) = take.recv() {
        while let Ok(newer) = take.try_recv() {
            playback = newer;
        }
        let sent = library.report_playback(&playback, device);
        if let Err(why) = &sent
            && !failing
        {
            log::warn!("playback report: {why}");
        }
        failing = sent.is_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, state: PlayState, position_s: f64) -> Seen {
        Seen::Song(Playback {
            id: id.to_string(),
            state,
            position_s,
            rate: 1.0,
        })
    }

    fn told(news: Option<Playback>) -> Option<(String, PlayState, u64)> {
        news.map(|p| (p.id, p.state, p.position_s.round() as u64))
    }

    #[test]
    fn only_changes_are_told() {
        use PlayState::{Paused, Playing, Stopped};
        let mut state = Told::default();
        let start = Instant::now();
        let mut at =
            |second: u64, seen: Seen| told(state.news(seen, start + Duration::from_secs(second)));
        let a = |id: &str, state, second| Some((id.to_string(), state, second));

        assert_eq!(at(0, Seen::Silent), None, "nothing was told yet");
        assert_eq!(at(0, song("a", Playing, 0.0)), a("a", Playing, 0));
        assert_eq!(at(60, song("a", Playing, 60.0)), None, "as worked out");
        assert_eq!(
            at(61, song("a", Playing, 90.0)),
            a("a", Playing, 90),
            "a seek"
        );
        assert_eq!(at(62, song("a", Paused, 91.0)), a("a", Paused, 91));
        assert_eq!(at(600, Seen::Between), None, "paused, not stopped");
        assert_eq!(at(700, song("a", Paused, 91.0)), None);
        assert_eq!(at(701, song("a", Playing, 91.0)), a("a", Playing, 91));
        assert_eq!(at(702, Seen::Between), None, "the next one is lined up");
        assert_eq!(at(703, song("b", Playing, 0.0)), a("b", Playing, 0));
        assert_eq!(at(713, Seen::Silent), a("b", Stopped, 10));
        assert_eq!(at(714, Seen::Silent), None, "once");
        assert_eq!(at(720, song("c", Playing, 0.0)), a("c", Playing, 0));
        assert_eq!(at(730, Seen::Between), None);
        assert_eq!(
            at(735, Seen::Between),
            a("c", Stopped, 15),
            "the queue is over"
        );
    }
}
