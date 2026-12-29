use std::fmt;

use klang_http::Failure;

/// Display texts never carry the address or the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    BadUrl,
    Unreachable,
    TimedOut,
    Rejected,
    Status(u16),
    Malformed,
    /// 404 or 503: the instance does not offer the call (400 for text search).
    NotOffered,
    /// No way between two songs: AudioMuse-AI has not analysed one of them.
    NoPath,
    /// 400: both ends of a way are one recording (copies share its id).
    SameSong,
    /// 400: the two songs leave no room for a transition.
    NoRoom,
    /// A song has no fade point: AudioMuse-AI does not know it.
    Unknown,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::BadUrl => "the address must start with http:// or https://",
            Error::Unreachable => "AudioMuse-AI did not answer",
            Error::TimedOut => "AudioMuse-AI took too long to answer",
            Error::Rejected => "AudioMuse-AI did not accept the API token",
            // A redirect klang may not follow, see `klang-http`.
            Error::Status(status @ 300..=399) => {
                return write!(
                    f,
                    "AudioMuse-AI redirects to an address klang does not follow (HTTP {status}); check the address in the settings"
                );
            }
            Error::Status(status) => {
                return write!(f, "AudioMuse-AI answered with an error (HTTP {status})");
            }
            Error::Malformed => "AudioMuse-AI sent an answer this player cannot read",
            Error::NotOffered => "this AudioMuse-AI does not offer that",
            Error::NoPath => "AudioMuse-AI found no way between these songs",
            Error::SameSong => "AudioMuse-AI takes both ends for one song",
            Error::NoRoom => "AudioMuse-AI found no room for a transition",
            Error::Unknown => "AudioMuse-AI does not know both songs",
        };

        f.write_str(text)
    }
}

impl std::error::Error for Error {}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Unreachable => Error::Unreachable,
            Failure::TimedOut => Error::TimedOut,
            Failure::BadUrl => Error::BadUrl,
        }
    }
}
