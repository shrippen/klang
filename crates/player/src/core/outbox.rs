//! The plays the server still has to hear of, oldest first, and when the next try is due.
//! Pure: the runner keeps the list in `unsent.yaml` and does the telling.
//!
//! ```text
//!  a song counts ─▶ add ─▶ next(now) ─▶ told: gone from the list, the next one
//!                               ▲  ├──▶ away: waits 30 s, doubling to 30 min
//!                               │  └──▶ refused: waits for a sign
//!                               └── heard: the server answered something
//! ```

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Plays kept at most; the oldest drop out.
pub(crate) const MOST: usize = 500;
const FIRST_WAIT: Duration = Duration::from_secs(30);
const MOST_WAIT: Duration = Duration::from_secs(30 * 60);

/// Whose plays: server address (without a sign-in in it) and user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Account {
    pub(crate) server: String,
    pub(crate) user: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct Unsent {
    pub(crate) server: String,
    pub(crate) user: String,
    pub(crate) song_id: String,
    /// Unix seconds when it was heard.
    pub(crate) at: i64,
    /// Sent once without a clear answer: it may have arrived.
    #[serde(default)]
    pub(crate) tried: bool,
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
}

impl Outbox {
    /// `plays` as kept; those of other accounts stay and are never sent.
    pub(crate) fn new(account: Account, plays: Vec<Unsent>) -> Outbox {
        Outbox {
            account,
            plays,
            state: State::Ready,
            wait: FIRST_WAIT,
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
            tried: false,
        });
        let over = self.plays.len().saturating_sub(MOST);
        self.plays.drain(..over);
        self.heard();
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

    /// The play to tell now, as it was before this try; from here on it counts as tried.
    pub(crate) fn next(&mut self, now: Instant) -> Option<Unsent> {
        match self.state {
            State::Ready => {}
            State::Until(due) if now >= due => {}
            _ => return None,
        }
        let account = &self.account;
        let play = self.plays.iter_mut().find(|play| play.of(account))?;
        let before = play.clone();
        play.tried = true;
        self.state = State::Sending(before.clone());

        Some(before)
    }

    pub(crate) fn done(&mut self, outcome: Outcome, now: Instant) {
        let State::Sending(sent) = std::mem::take(&mut self.state) else {
            return;
        };
        let kept = self.plays.iter().position(|play| play.same(&sent));
        match outcome {
            Outcome::Done => {
                if let Some(at) = kept {
                    self.plays.remove(at);
                }
                self.wait = FIRST_WAIT;
            }
            Outcome::Away => self.put_off(now),
            // This try says nothing of the play: it is as before.
            Outcome::Unsent | Outcome::Refused => {
                if let Some(at) = kept {
                    self.plays[at].tried = sent.tried;
                }
                match outcome {
                    Outcome::Refused => self.state = State::Halted,
                    _ => self.put_off(now),
                }
            }
        }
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

    fn sends(outbox: &mut Outbox, now: Instant) -> Option<(String, bool)> {
        outbox.next(now).map(|play| (play.song_id, play.tried))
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
        assert!(outbox.plays()[0].tried, "it may have arrived");
    }

    /// A try before may have arrived: one that never did changes nothing about that.
    #[test]
    fn a_try_that_never_left_leaves_the_play_as_it_was() {
        let mut outbox = outbox(&["a"]);
        let now = Instant::now();
        outbox.next(now);
        outbox.done(Outcome::Unsent, now);
        assert!(!outbox.plays()[0].tried);
        assert_eq!(sends(&mut outbox, now), None, "waits");

        assert_eq!(
            sends(&mut outbox, now + FIRST_WAIT),
            Some(("a".into(), false))
        );
        outbox.done(Outcome::Away, now);
        outbox.heard();
        outbox.next(now);
        outbox.done(Outcome::Unsent, now);
        assert!(outbox.plays()[0].tried);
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
        assert!(!outbox.plays()[0].tried, "it did not arrive");
        outbox.heard();
        assert_eq!(sends(&mut outbox, now), Some(("a".into(), false)));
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
