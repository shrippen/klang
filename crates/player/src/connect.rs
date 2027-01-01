//! Whether each server answers, told apart so the person sees which one needs fixing and why.

use crate::settings::Settings;

/// What went wrong with one server, in kinds the app can put into words.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// No address given.
    Missing,
    /// Not an http:// or https:// address.
    BadAddress,
    Unreachable,
    TimedOut,
    /// User, password or token not accepted.
    Rejected,
    /// It answered, but not as expected; the detail says how.
    Answer(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    /// Not set up (an optional server without address).
    Off,
    Ok,
    /// It answers over http at `url`: others in the network can read along. `https`: the
    /// address it leads to, if it does.
    Readable {
        url: String,
        https: Option<String>,
    },
    Failed(Problem),
}

impl Check {
    /// Whether the server answered as it should.
    pub fn answers(&self) -> bool {
        matches!(self, Check::Ok | Check::Readable { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checks {
    pub navidrome: Check,
    pub audiomuse: Check,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::Missing => write!(f, "no address set"),
            Problem::BadAddress => write!(f, "the address must start with http:// or https://"),
            Problem::Unreachable => write!(f, "not reachable"),
            Problem::TimedOut => write!(f, "no answer in time"),
            Problem::Rejected => write!(f, "user, password or token not accepted"),
            Problem::Answer(detail) => write!(f, "{detail}"),
        }
    }
}

/// The Navidrome client for `settings`; the one place its connection is assembled.
/// A blank address is `BadUrl`.
pub(crate) fn navidrome_client(
    settings: &Settings,
) -> Result<klang_navidrome::Client, klang_navidrome::Error> {
    klang_navidrome::Client::new(&klang_navidrome::Config {
        url: settings.navidrome.url.trim().to_string(),
        user: settings.navidrome.user.clone(),
        password: settings.navidrome.password.clone(),
    })
}

/// The AudioMuse-AI client for `settings`, or `None` when it is not set up (blank address).
pub(crate) fn audiomuse_client(
    settings: &Settings,
) -> Result<Option<klang_audiomuse::Client>, klang_audiomuse::Error> {
    let url = settings.audiomuse.url.trim();
    if url.is_empty() {
        return Ok(None);
    }
    klang_audiomuse::Client::new(url, settings.audiomuse.token.trim()).map(Some)
}

/// Asks both servers of `settings`. Blocking: up to the clients' timeouts.
/// The one check; the app and `klang-cli check` both call it.
pub fn check(settings: &Settings) -> Checks {
    Checks {
        navidrome: ask_navidrome(settings),
        audiomuse: ask_audiomuse(settings),
    }
}

fn ask_navidrome(settings: &Settings) -> Check {
    use klang_navidrome::Error;
    if settings.navidrome.url.trim().is_empty() {
        return Check::Failed(Problem::Missing);
    }
    let answer = navidrome_client(settings).and_then(|client| client.ping().map(|()| client));
    match answer {
        Ok(client) if client.is_readable() => Check::Readable {
            url: settings.navidrome.url.clone(),
            https: client.secure_base(),
        },
        Ok(_) => Check::Ok,
        Err(Error::BadUrl) => Check::Failed(Problem::BadAddress),
        Err(Error::Unreachable) => Check::Failed(Problem::Unreachable),
        Err(Error::TimedOut) => Check::Failed(Problem::TimedOut),
        Err(Error::Auth) => Check::Failed(Problem::Rejected),
        Err(other) => Check::Failed(Problem::Answer(other.to_string())),
    }
}

fn ask_audiomuse(settings: &Settings) -> Check {
    use klang_audiomuse::Error;
    let client = match audiomuse_client(settings) {
        Ok(Some(client)) => client,
        Ok(None) => return Check::Off,
        Err(Error::BadUrl) => return Check::Failed(Problem::BadAddress),
        Err(other) => return Check::Failed(Problem::Answer(other.to_string())),
    };
    match client.health() {
        Ok(()) => Check::Ok,
        Err(Error::BadUrl) => Check::Failed(Problem::BadAddress),
        Err(Error::Unreachable) => Check::Failed(Problem::Unreachable),
        Err(Error::TimedOut) => Check::Failed(Problem::TimedOut),
        Err(Error::Rejected) => Check::Failed(Problem::Rejected),
        Err(other) => Check::Failed(Problem::Answer(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misspelt_scheme_is_a_bad_address_and_no_audiomuse_is_off() {
        let mut settings = Settings::default();
        settings.navidrome.url = "https.//music.lan".into();
        let checks = check(&settings);
        assert_eq!(checks.navidrome, Check::Failed(Problem::BadAddress));
        assert_eq!(checks.audiomuse, Check::Off);
    }

    #[test]
    fn no_navidrome_address_is_missing() {
        assert_eq!(
            check(&Settings::default()).navidrome,
            Check::Failed(Problem::Missing)
        );
    }

    #[test]
    fn a_bad_audiomuse_address_is_told_apart() {
        let mut settings = Settings::default();
        settings.audiomuse.url = "music.lan:8000".into();
        assert_eq!(
            check(&settings).audiomuse,
            Check::Failed(Problem::BadAddress)
        );
    }
}
