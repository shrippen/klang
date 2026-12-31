use std::fmt;

use klang_http::{Arrival, Failure};

/// Display texts never carry the address, password, token or salt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Unreachable,
    TimedOut,
    Auth,
    Server {
        code: u32,
        message: String,
    },
    Status(u16),
    Malformed,
    /// The address of the sign-in leads somewhere else.
    LedAway,
    /// The sign-in of the server's own API is not there: a proxy that lets only `/rest`
    /// through, say.
    NoLogin,
    /// The sign-in would send the password over http, and nobody said yes to that.
    PlainLogin,
    NotFound,
    BadUrl,
    /// Rules that are not complete, e.g. no condition or an empty value.
    BadRules,
    /// Rules klang cannot express: it never writes over them.
    ForeignRules,
    Io(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unreachable => f.write_str("Navidrome did not answer"),
            Error::TimedOut => f.write_str("Navidrome took too long to answer"),
            Error::Auth => f.write_str("Navidrome did not accept the user name or password"),
            Error::Server { code, message } => {
                write!(f, "Navidrome reported an error ({code}): {message}")
            }
            // A redirect the client may not follow, see `klang-http`.
            Error::Status(status @ 300..=399) => write!(
                f,
                "Navidrome redirects to an address klang does not follow (HTTP {status}); check the address in the settings"
            ),
            Error::Status(status) => write!(f, "Navidrome answered with an error (HTTP {status})"),
            Error::Malformed => f.write_str("Navidrome sent an answer that cannot be read"),
            Error::LedAway => f.write_str(
                "The Navidrome address leads elsewhere, so klang did not sign in; check the address in the settings",
            ),
            Error::NoLogin => f.write_str(
                "Navidrome does not offer its sign-in (/auth/login), perhaps closed by a proxy in front of it",
            ),
            Error::PlainLogin => f.write_str(
                "Navidrome is reached over http, so the password would be readable in the network; klang did not sign in",
            ),
            Error::NotFound => f.write_str("Navidrome does not have that item"),
            Error::BadUrl => {
                f.write_str("The Navidrome address must start with http:// or https://")
            }
            Error::BadRules => f.write_str("The rules are not complete"),
            Error::ForeignRules => f.write_str("These rules cannot be changed here"),
            Error::Io(message) => write!(f, "Could not write the file: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// A call that failed, and whether the server may have got it all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undelivered {
    pub error: Error,
    pub arrival: Arrival,
}

/// An error that says nothing of the way there.
impl From<Error> for Undelivered {
    fn from(error: Error) -> Self {
        Undelivered {
            error,
            arrival: Arrival::Maybe,
        }
    }
}

impl From<Undelivered> for Error {
    fn from(undelivered: Undelivered) -> Self {
        undelivered.error
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Io(error.to_string())
    }
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Unreachable => Error::Unreachable,
            Failure::TimedOut => Error::TimedOut,
            Failure::BadUrl => Error::BadUrl,
        }
    }
}
