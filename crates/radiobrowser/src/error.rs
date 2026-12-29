use std::fmt;

use klang_http::Failure;

/// Display texts never carry an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Unreachable,
    TimedOut,
    Status(u16),
    Malformed,
    /// More than klang is willing to take.
    TooLarge,
    /// A list without a single station.
    Empty,
    /// The person's yes was taken back before the next connection.
    NotAllowed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::Unreachable => "Radio Browser did not answer",
            Error::TimedOut => "Radio Browser took too long to answer",
            Error::Status(status) => {
                return write!(f, "Radio Browser answered with an error (HTTP {status})");
            }
            Error::Malformed => "Radio Browser sent an answer this player cannot read",
            Error::TooLarge => "Radio Browser's list is larger than klang takes",
            Error::Empty => "Radio Browser's list is empty",
            Error::NotAllowed => "Radio Browser is not allowed",
        };

        f.write_str(text)
    }
}

impl std::error::Error for Error {}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Unreachable | Failure::BadUrl => Error::Unreachable,
            Failure::TimedOut => Error::TimedOut,
        }
    }
}
