use std::fmt;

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
            Error::Status(status) => {
                return write!(f, "AudioMuse-AI answered with an error (HTTP {status})");
            }
            Error::Malformed => "AudioMuse-AI sent an answer this player cannot read",
            Error::NotOffered => "this AudioMuse-AI does not offer that",
            Error::NoRoom => "AudioMuse-AI found no room for a transition",
            Error::Unknown => "AudioMuse-AI does not know both songs",
        };

        f.write_str(text)
    }
}

impl std::error::Error for Error {}
