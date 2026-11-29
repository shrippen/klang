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
    Failed(Problem),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checks {
    pub navidrome: Check,
    pub audiomuse: Check,
}

/// Asks both servers of `settings`. Blocking: up to the clients' timeouts.
pub fn check(settings: &Settings) -> Checks {
    Checks {
        navidrome: navidrome(settings),
        audiomuse: audiomuse(settings),
    }
}

fn navidrome(settings: &Settings) -> Check {
    use klang_navidrome::Error;
    if settings.navidrome.url.trim().is_empty() {
        return Check::Failed(Problem::Missing);
    }
    let config = klang_navidrome::Config {
        url: settings.navidrome.url.trim().to_string(),
        user: settings.navidrome.user.clone(),
        password: settings.navidrome.password.clone(),
    };
    let answer = klang_navidrome::Client::new(&config).and_then(|client| client.ping());
    match answer {
        Ok(()) => Check::Ok,
        Err(Error::BadUrl) => Check::Failed(Problem::BadAddress),
        Err(Error::Unreachable) => Check::Failed(Problem::Unreachable),
        Err(Error::TimedOut) => Check::Failed(Problem::TimedOut),
        Err(Error::Auth) => Check::Failed(Problem::Rejected),
        Err(other) => Check::Failed(Problem::Answer(other.to_string())),
    }
}

fn audiomuse(settings: &Settings) -> Check {
    use klang_audiomuse::Error;
    let url = settings.audiomuse.url.trim();
    if url.is_empty() {
        return Check::Off;
    }
    let answer = klang_audiomuse::Client::new(url, settings.audiomuse.token.trim())
        .and_then(|client| client.health());
    match answer {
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
