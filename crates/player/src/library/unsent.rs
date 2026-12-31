//! Telling the server of one play, also one it may have heard of already.

use super::Library;
use crate::core::{Account, Outcome, Sent, Unsent};
use crate::source::{Listed, Miss, Source};

impl Library {
    /// Whose plays this library counts; none: there is no server to tell later (the demo).
    pub(crate) fn account(&self) -> Option<Account> {
        let owner = self.source().ok()?.owner()?;
        let (server, user) = owner.split_once('\n')?;

        Some(Account {
            server: without_login(server),
            user: user.to_string(),
        })
    }

    /// One try at `play`, as it was before this try. Blocking.
    pub(crate) fn tell(&self, play: &Unsent) -> Outcome {
        match self.source() {
            Ok(source) => tell(source, play),
            Err(_) => Outcome::Away,
        }
    }
}

fn tell(source: &dyn Source, play: &Unsent) -> Outcome {
    // It may have arrived with only the answer lost: the server's list says. Where it cannot,
    // one play too few is better than one twice.
    if play.sent != Sent::Never {
        match source.counted(&play.song_id, play.at) {
            Ok(Listed::No) => {}
            Ok(Listed::Yes) => return Outcome::Done,
            Ok(Listed::Broken(why)) => {
                log::warn!("scrobble: cannot look up what arrived: {why}");
                return Outcome::Unlisted;
            }
            Ok(Listed::Untold) => {
                log::warn!("scrobble: not sent again, the server does not tell what it has");
                return Outcome::Done;
            }
            Err(miss) => return after(miss),
        }
    }

    match source.scrobble_at(&play.song_id, play.at) {
        Ok(()) => Outcome::Done,
        Err(miss) => after(miss),
    }
}

fn after(miss: Miss) -> Outcome {
    match miss {
        Miss::Away(why) => {
            log::warn!("scrobble: {why}");
            Outcome::Away
        }
        Miss::Unsent(why) => {
            log::warn!("scrobble: {why}");
            Outcome::Unsent
        }
        Miss::Refused(why) => {
            log::warn!("scrobble: {why}");
            Outcome::Refused
        }
        Miss::Lost(why) => {
            log::warn!("scrobble, given up: {why}");
            Outcome::Done
        }
    }
}

/// `http://user:password@host/path` as `http://host/path`: no password goes into a file.
fn without_login(address: &str) -> String {
    let Some((scheme, rest)) = address.split_once("://") else {
        return address.to_string();
    };
    let (server, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = server.rsplit_once('@').map_or(server, |(_, host)| host);

    format!("{scheme}://{host}{path}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a song the server does not have is given up.
    #[test]
    fn what_a_failure_means_for_the_play() {
        use klang_navidrome::Error as Nd;
        let meant = |error| after(Miss::from(error));

        assert_eq!(meant(Nd::NotFound), Outcome::Done);
        assert_eq!(meant(Nd::Auth), Outcome::Refused);
        for error in [
            Nd::Unreachable,
            Nd::TimedOut,
            Nd::Status(503),
            Nd::Status(429),
            Nd::Malformed,
        ] {
            assert_eq!(meant(error), Outcome::Away);
        }
    }

    #[test]
    fn a_sign_in_in_the_address_stays_out() {
        assert_eq!(
            without_login("http://mira:secret@music.example:4533/nd"),
            "http://music.example:4533/nd"
        );
        assert_eq!(
            without_login("https://music.example/a@b"),
            "https://music.example/a@b"
        );
    }
}
