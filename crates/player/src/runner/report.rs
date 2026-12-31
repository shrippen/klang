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

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use klang_navidrome::{PlayState, Playback};

use super::outbox::News;
use crate::library::{Asked, Error, Library};
use crate::serverqueue;
use crate::{Status, Tempo};

/// A place this far off what the server works out is told.
const SLACK_S: f64 = 3.0;
/// No song for this long is a stop: the next one is not just being lined up.
const GAP: Duration = Duration::from_secs(5);
/// How long closing waits for the last word at most.
const CLOSE_WAIT: Duration = Duration::from_secs(1);
/// A report that did not get through goes again after this long,
const RETRY_EVERY: Duration = Duration::from_secs(30);
/// this many times at most.
const RETRIES: usize = 5;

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
    /// With when its place held.
    send: Sender<(Playback, Instant)>,
    /// Closes when the thread ended.
    ended: Receiver<()>,
}

impl Reports {
    /// `answers` hears of every report the server took.
    pub(super) fn new(library: Library, answers: Sender<News>) -> Reports {
        let (send, take) = crossbeam_channel::unbounded();
        let (ending, ended) = crossbeam_channel::bounded(0);
        thread::Builder::new()
            .name("klang-report".into())
            .spawn(move || {
                let device = serverqueue::device();
                let send = |playback: &Playback| {
                    let asked = library.report_playback(playback, &device)?;
                    if asked == Asked::Server {
                        let _ = answers.send(News::Answers);
                    }
                    Ok(())
                };
                sender(&take, send, RETRY_EVERY);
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
        let now = Instant::now();
        if let Some(playback) = self.told.news(Seen::of(status, loaded), now) {
            let _ = self.send.send((playback, now));
        }
    }

    /// The player ends: the server hears of the stop, if it answers soon.
    pub(super) fn close(&mut self) {
        let now = Instant::now();
        if let Some(playback) = self.told.stop(now) {
            let _ = self.send.send((playback, now));
        }
        // No more to come: the thread sends what it has and ends.
        self.send = crossbeam_channel::unbounded().0;
        let _ = self.ended.recv_timeout(CLOSE_WAIT);
    }
}

/// Sends until the player ends. What failed goes again, [`RETRIES`] times at most and while
/// nothing newer came. A failure is one line in the log until the next success.
fn sender(
    take: &Receiver<(Playback, Instant)>,
    mut send: impl FnMut(&Playback) -> Result<(), Error>,
    every: Duration,
) {
    let mut failing = false;
    let mut unsent: Option<(Playback, Instant, usize)> = None;
    loop {
        let next = match unsent {
            Some(_) => take.recv_timeout(every),
            None => take.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let (playback, since, tries) = match (next, unsent.take()) {
            (Ok(newer), _) => {
                let (playback, since) = take.try_iter().last().unwrap_or(newer);
                (playback, since, 0)
            }
            (Err(RecvTimeoutError::Timeout), Some(again)) => again,
            _ => return,
        };
        let current = Playback {
            position_s: worked_out(&playback, since, Instant::now()),
            ..playback.clone()
        };
        let Err(why) = send(&current) else {
            failing = false;
            continue;
        };
        if !failing {
            log::warn!("playback report: {why}");
        }
        failing = true;
        unsent = (tries < RETRIES).then_some((playback, since, tries + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tuning;
    use super::*;
    use crate::core::{Core, Input, Kept};
    use crate::{AirState, OnAir, Settings};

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

    /// Runs the sender on `sends` failures in a row, then success; what it sent.
    fn sent_after(sends: usize) -> Vec<Playback> {
        const EVERY: Duration = Duration::from_millis(20);
        let (give, take) = crossbeam_channel::unbounded();
        let (tell, told) = crossbeam_channel::unbounded();
        let mut failures = sends;
        let thread = thread::spawn(move || {
            let send = |playback: &Playback| {
                let _ = tell.send(playback.clone());
                if failures == 0 {
                    return Ok(());
                }
                failures -= 1;
                Err(Error::NotFound)
            };
            sender(&take, send, EVERY);
        });
        let Seen::Song(playback) = song("a", PlayState::Playing, 10.0) else {
            unreachable!()
        };
        give.send((playback, Instant::now())).unwrap();
        thread::sleep(EVERY * 20);
        drop(give);
        thread.join().unwrap();
        told.try_iter().collect()
    }

    /// As after a call that hung before the thread came to this one.
    #[test]
    fn a_report_that_waited_tells_the_place_by_now() {
        let (give, take) = crossbeam_channel::unbounded();
        let Seen::Song(playback) = song("a", PlayState::Playing, 600.0) else {
            unreachable!()
        };
        let waited = Instant::now() - Duration::from_secs(13);
        give.send((playback, waited)).unwrap();
        drop(give);
        let mut sent = Vec::new();
        let send = |playback: &Playback| {
            sent.push(playback.position_s);
            Ok(())
        };
        sender(&take, send, RETRY_EVERY);
        assert!(sent[0] >= 613.0, "{sent:?}");
    }

    #[test]
    fn a_report_that_failed_goes_again() {
        let sent = sent_after(1);
        assert_eq!(sent.len(), 2);
        assert!(sent[1].position_s > sent[0].position_s, "worked out anew");
    }

    #[test]
    fn a_server_that_keeps_refusing_is_left_alone() {
        assert_eq!(sent_after(usize::MAX).len(), 1 + RETRIES);
    }

    #[test]
    fn what_the_status_says_of_the_queue() {
        let songs = |id: &str| klang_navidrome::Song {
            id: id.to_string(),
            ..Default::default()
        };
        let status = Status {
            song: Some(songs("a")),
            position_s: 12.0,
            ..Status::default()
        };
        let playing = song("a", PlayState::Playing, 12.0);
        assert_eq!(Seen::of(&status, true), playing);
        assert_eq!(Seen::of(&status, false), Seen::Between, "still loading");
        let with = |change: fn(&mut Status)| {
            let mut status = status.clone();
            change(&mut status);
            Seen::of(&status, true)
        };
        assert_eq!(with(|s| s.song = None), Seen::Between);
        assert_eq!(
            with(|s| s.paused = true),
            song("a", PlayState::Paused, 12.0)
        );
        let Seen::Song(faster) = with(|s| s.tempo = Some(Tempo::of(150))) else {
            panic!("a song");
        };
        assert_eq!(faster.rate, 1.5);
        assert_eq!(with(|s| s.scene = true), Seen::Silent);
        assert_eq!(with(|s| s.ambience = Some("wetter".into())), Seen::Silent);
        assert_eq!(
            with(|s| {
                s.on_air = Some(OnAir {
                    id: "r".into(),
                    origin: Default::default(),
                    name: "Funk".into(),
                    cover: None,
                    home_page: None,
                    state: AirState::Playing,
                    title: String::new(),
                    song: None,
                    why: String::new(),
                    tape: None,
                })
            }),
            Seen::Silent
        );

        // A queue kept from the last run waits for its song.
        let mut core = Core::new(tuning(&Settings::default()));
        let kept = Kept {
            at: Some(0),
            songs: vec![songs("a")],
            ..Kept::default()
        };
        core.step(Input::Restore(kept), Instant::now());
        let waits = Status {
            queue: core.queue(),
            ..status.clone()
        };
        assert!(waits.queue.waits().is_some());
        assert_eq!(Seen::of(&waits, true), Seen::Silent);
    }
}
