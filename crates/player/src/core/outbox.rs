//! The plays the server still has to hear of, oldest first, and when the next try is due.
//! Pure: the runner keeps the list in `unsent.yaml` and does the telling.
//!
//! ```text
//!  a song counts ─▶ add ─▶ next(now) ─▶ told: gone from the list, the next one
//!                               ▲  ├──▶ away: waits 30 s, doubling to 30 min
//!                               │  ├──▶ refused: waits for a sign
//!                               │  └──▶ unlisted: may have arrived and the server cannot be
//!                               │       asked; steps aside, the never sent go on
//!                               └── heard: the server answered something
//! ```

use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize};
use serde_norway::Value;

/// Plays kept at most; the oldest drop out.
pub(crate) const MOST: usize = 500;
const FIRST_WAIT: Duration = Duration::from_secs(30);
const MOST_WAIT: Duration = Duration::from_secs(30 * 60);
/// The server's list failing while the server answers is asked again this much later at most.
const MOST_LOOKUP_WAIT: Duration = Duration::from_secs(6 * 60 * 60);
/// Look ups failed so often give a play up, after a day and a half at least: one too few is
/// better than one twice.
const MOST_LOOKUPS: u32 = 16;

/// Whose plays: server address (without a sign-in in it) and user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Account {
    pub(crate) server: String,
    pub(crate) user: String,
}

/// Whether a play left for the server before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub(crate) enum Sent {
    #[default]
    Never,
    /// Without a clear answer: it may have arrived. `failed` look ups could not say.
    Maybe {
        #[serde(default)]
        failed: u32,
    },
}

/// A state a later klang wrote: it may have arrived, so nothing is counted twice.
fn known_or_maybe<'de, D: Deserializer<'de>>(written: D) -> Result<Sent, D::Error> {
    let written = Value::deserialize(written)?;
    Ok(Sent::deserialize(written).unwrap_or(Sent::Maybe { failed: 0 }))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct Unsent {
    pub(crate) server: String,
    pub(crate) user: String,
    pub(crate) song_id: String,
    /// Unix seconds when it was heard.
    pub(crate) at: i64,
    #[serde(default, deserialize_with = "known_or_maybe")]
    pub(crate) sent: Sent,
}

impl Unsent {
    fn of(&self, account: &Account) -> bool {
        self.server == account.server && self.user == account.user
    }

    fn same(&self, other: &Unsent) -> bool {
        let account = self.server == other.server && self.user == other.user;
        account && self.song_id == other.song_id && self.at == other.at
    }
}

/// What became of one try.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Counted, or never to be: it leaves the list.
    Done,
    /// No usable answer: it may have arrived.
    Away,
    /// It never reached the server.
    Unsent,
    /// The sign-in was not accepted: it did not arrive.
    Refused,
    /// The server answers, but cannot be asked whether the play arrived.
    Unlisted,
}

#[derive(Default)]
enum State {
    #[default]
    Ready,
    Sending(Unsent),
    Until(Instant),
    /// Refused: asking again by the clock could lock the account.
    Halted,
}

pub(crate) struct Outbox {
    account: Account,
    plays: Vec<Unsent>,
    state: State,
    wait: Duration,
    /// Before this no play that may have arrived is looked up; no answer ends this wait, so a
    /// refused sign-in of the list is not tried again at each.
    lookup_due: Option<Instant>,
    lookup_wait: Duration,
}

impl Outbox {
    /// `plays` as kept; those of other accounts stay and are never sent.
    pub(crate) fn new(account: Account, plays: Vec<Unsent>) -> Outbox {
        Outbox {
            account,
            plays,
            state: State::Ready,
            wait: FIRST_WAIT,
            lookup_due: None,
            lookup_wait: FIRST_WAIT,
        }
    }

    pub(crate) fn plays(&self) -> &[Unsent] {
        &self.plays
    }

    /// A song counted: it is told after those before it, and is a reason to try.
    pub(crate) fn add(&mut self, song_id: String, at: i64) {
        self.plays.push(Unsent {
            server: self.account.server.clone(),
            user: self.account.user.clone(),
            song_id,
            at,
            sent: Sent::Never,
        });
        let over = self.plays.len().saturating_sub(MOST);
        self.plays.drain(..over);
        self.heard();
    }

    /// Takes the play added last back out of the list.
    pub(crate) fn take_newest(&mut self) -> Option<Unsent> {
        self.plays.pop()
    }

    fn put_off(&mut self, now: Instant) {
        self.state = State::Until(now + self.wait);
        self.wait = (self.wait * 2).min(MOST_WAIT);
    }

    /// The server answered something: no need to wait.
    pub(crate) fn heard(&mut self) {
        if matches!(self.state, State::Until(_) | State::Halted) {
            self.state = State::Ready;
        }
    }

    /// The play to tell now, as it was before this try; from here on it may have arrived.
    pub(crate) fn next(&mut self, now: Instant) -> Option<Unsent> {
        match self.state {
            State::Ready => {}
            State::Until(due) if now >= due => {}
            _ => return None,
        }
        let account = &self.account;
        let may_look = self.lookup_due.is_none_or(|due| now >= due);
        let due = |play: &&mut Unsent| play.of(account) && (may_look || play.sent == Sent::Never);
        let play = self.plays.iter_mut().find(due)?;
        let before = play.clone();
        if play.sent == Sent::Never {
            play.sent = Sent::Maybe { failed: 0 };
        }
        self.state = State::Sending(before.clone());

        Some(before)
    }

    /// Takes in what became of the try; how many plays are given up over it.
    pub(crate) fn done(&mut self, outcome: Outcome, now: Instant) -> usize {
        let State::Sending(sent) = std::mem::take(&mut self.state) else {
            return 0;
        };
        match outcome {
            Outcome::Done => {
                self.plays.retain(|play| !play.same(&sent));
                self.wait = FIRST_WAIT;
                if sent.sent != Sent::Never {
                    self.lookup_due = None;
                    self.lookup_wait = FIRST_WAIT;
                }
            }
            Outcome::Away => self.put_off(now),
            // These tries say nothing of the play: it is as before.
            Outcome::Unsent => {
                self.restore(&sent);
                self.put_off(now);
            }
            Outcome::Refused => {
                self.restore(&sent);
                self.state = State::Halted;
            }
            Outcome::Unlisted => {
                self.restore(&sent);
                return self.unlisted(now);
            }
        }

        0
    }

    fn restore(&mut self, sent: &Unsent) {
        if let Some(play) = self.plays.iter_mut().find(|play| play.same(sent)) {
            play.sent = sent.sent;
        }
    }

    /// The list failed, for every play that would be looked up in it alike.
    fn unlisted(&mut self, now: Instant) -> usize {
        self.lookup_due = Some(now + self.lookup_wait);
        self.lookup_wait = (self.lookup_wait * 2).min(MOST_LOOKUP_WAIT);

        let account = &self.account;
        for play in self.plays.iter_mut().filter(|play| play.of(account)) {
            if let Sent::Maybe { failed } = &mut play.sent {
                *failed += 1;
            }
        }
        let held = self.plays.len();
        let given_up =
            |play: &Unsent| matches!(play.sent, Sent::Maybe { failed } if failed >= MOST_LOOKUPS);
        self.plays
            .retain(|play| !play.of(account) || !given_up(play));

        held - self.plays.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(user: &str) -> Account {
        Account {
            server: "http://music.example".into(),
            user: user.into(),
        }
    }

    fn outbox(songs: &[&str]) -> Outbox {
        let mut outbox = Outbox::new(account("mira"), Vec::new());
        for (at, song) in songs.iter().enumerate() {
            outbox.add(song.to_string(), at as i64);
        }
        outbox
    }

    fn ids(outbox: &Outbox) -> Vec<&str> {
        outbox.plays().iter().map(|p| p.song_id.as_str()).collect()
    }

    /// The song, and whether it may have arrived before.
    fn sends(outbox: &mut Outbox, now: Instant) -> Option<(String, bool)> {
        outbox
            .next(now)
            .map(|play| (play.song_id, play.sent != Sent::Never))
    }

    #[test]
    fn one_at_a_time_oldest_first() {
        let mut outbox = outbox(&["a", "b"]);
        let now = Instant::now();

        assert_eq!(sends(&mut outbox, now), Some(("a".into(), false)));
        assert_eq!(sends(&mut outbox, now), None, "one is on its way");
        outbox.done(Outcome::Done, now);
        assert_eq!(sends(&mut outbox, now), Some(("b".into(), false)));
        outbox.done(Outcome::Done, now);
        assert_eq!(sends(&mut outbox, now), None);
        assert!(outbox.plays().is_empty());
    }

    #[test]
    fn a_server_away_is_asked_ever_more_rarely() {
        let mut outbox = outbox(&["a"]);
        let mut now = Instant::now();
        let mut waits = Vec::new();
        for _ in 0..9 {
            assert!(outbox.next(now).is_some());
            outbox.done(Outcome::Away, now);
            let mut wait = Duration::ZERO;
            while outbox.next(now + wait).is_none() {
                wait += FIRST_WAIT;
            }
            // That probe took the play: hand it back without doubling.
            outbox.state = State::Ready;
            now += wait;
            waits.push(wait.as_secs());
        }

        assert_eq!(waits, [30, 60, 120, 240, 480, 960, 1800, 1800, 1800]);
        assert_ne!(outbox.plays()[0].sent, Sent::Never, "it may have arrived");
    }

    /// A try before may have arrived: one that never did changes nothing about that.
    #[test]
    fn a_try_that_never_left_leaves_the_play_as_it_was() {
        let mut outbox = outbox(&["a"]);
        let now = Instant::now();
        outbox.next(now);
        outbox.done(Outcome::Unsent, now);
        assert_eq!(outbox.plays()[0].sent, Sent::Never);
        assert_eq!(sends(&mut outbox, now), None, "waits");

        assert_eq!(
            sends(&mut outbox, now + FIRST_WAIT),
            Some(("a".into(), false))
        );
        outbox.done(Outcome::Away, now);
        outbox.heard();
        outbox.next(now);
        outbox.done(Outcome::Unsent, now);
        assert_ne!(outbox.plays()[0].sent, Sent::Never);
    }

    #[test]
    fn an_answer_or_a_new_play_ends_the_waiting() {
        let mut outbox = outbox(&["a"]);
        let now = Instant::now();
        outbox.next(now);
        outbox.done(Outcome::Away, now);
        assert_eq!(sends(&mut outbox, now), None);
        outbox.heard();
        assert_eq!(sends(&mut outbox, now), Some(("a".into(), true)));

        outbox.done(Outcome::Away, now);
        outbox.add("b".into(), 9);
        assert_eq!(sends(&mut outbox, now), Some(("a".into(), true)), "order");
    }

    #[test]
    fn a_refused_sign_in_keeps_the_list_and_waits_for_a_sign() {
        let mut outbox = outbox(&["a"]);
        let now = Instant::now();
        outbox.next(now);
        outbox.done(Outcome::Refused, now);

        assert_eq!(sends(&mut outbox, now + MOST_WAIT * 10), None);
        assert_eq!(ids(&outbox), ["a"]);
        assert_eq!(outbox.plays()[0].sent, Sent::Never, "it did not arrive");
        outbox.heard();
        assert_eq!(sends(&mut outbox, now), Some(("a".into(), false)));
    }

    /// Each look up after a longer wait of its own, whatever else the server answers.
    #[test]
    fn a_play_that_cannot_be_looked_up_steps_aside_and_is_given_up_in_the_end() {
        let mut outbox = outbox(&["a"]);
        let mut now = Instant::now();
        outbox.next(now);
        outbox.done(Outcome::Away, now);
        outbox.heard();

        let mut waits = Vec::new();
        for n in 1..=MOST_LOOKUPS {
            assert_eq!(sends(&mut outbox, now), Some(("a".into(), true)));
            let given_up = outbox.done(Outcome::Unlisted, now);
            assert_eq!(given_up, usize::from(n == MOST_LOOKUPS));
            outbox.add(format!("s{n}"), i64::from(n));
            assert_eq!(sends(&mut outbox, now), Some((format!("s{n}"), false)));
            outbox.done(Outcome::Done, now);
            assert_eq!(sends(&mut outbox, now), None, "not yet again");
            let wait = outbox.lookup_wait.min(MOST_LOOKUP_WAIT);
            waits.push(wait);
            now += wait;
        }

        assert!(outbox.plays().is_empty());
        let all: Duration = waits.iter().sum();
        assert!(all > Duration::from_secs(36 * 60 * 60), "{all:?}");
    }

    #[test]
    fn another_accounts_plays_are_kept_and_never_sent() {
        let theirs = outbox(&["a"]).plays().to_vec();
        for other in [
            account("ben"),
            Account {
                server: "http://else.example".into(),
                user: "mira".into(),
            },
        ] {
            let mut outbox = Outbox::new(other, theirs.clone());
            assert_eq!(outbox.next(Instant::now()), None);
            outbox.add("mine".into(), 5);
            assert_eq!(sends(&mut outbox, Instant::now()).unwrap().0, "mine");
            assert_eq!(ids(&outbox), ["a", "mine"]);
        }
    }

    #[test]
    fn the_oldest_drop_out_also_the_one_on_its_way() {
        let mut outbox = outbox(&["a"]);
        outbox.next(Instant::now());
        for at in 1..=MOST {
            outbox.add(format!("s{at}"), at as i64);
        }
        assert_eq!(outbox.plays().len(), MOST);
        assert_eq!(ids(&outbox)[0], "s1");

        outbox.done(Outcome::Done, Instant::now());
        assert_eq!(outbox.plays().len(), MOST, "nothing else left with it");
    }
}
