//! Fetches OPRA's file from the mirror its readers are asked to use
//! (<https://github.com/opra-project/OPRA/blob/main/docs/CONSUMING.md>), with limits on size
//! and time.

use std::fmt;
use std::io::{self, BufReader, Read};
use std::time::Duration;

use klang_http::{Agent, Body, Call, Failure};

use crate::parse::{Headphone, parse};

const ADDRESS: &str = "https://opra.roonlabs.net/database_v1.jsonl";
/// Names the program and nothing about the person.
const AGENT: &str = concat!("klang/", env!("CARGO_PKG_VERSION"));
const FETCH_MOST: Duration = Duration::from_secs(120);
/// Five times the unpacked file of 2026 (12.6 MB; 1.2 MB as sent).
const LIST_BYTES: u64 = 64 * 1024 * 1024;
const OK: u16 = 200;

/// Display texts never carry an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Unreachable,
    TimedOut,
    Status(u16),
    /// More than klang is willing to take.
    TooLarge,
    /// A list without a single headphone.
    Empty,
    /// The person's yes was taken back before the request.
    NotAllowed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::Unreachable => "OPRA did not answer",
            Error::TimedOut => "OPRA took too long to answer",
            Error::Status(status) => {
                return write!(f, "OPRA answered with an error (HTTP {status})");
            }
            Error::TooLarge => "OPRA's list is larger than klang takes",
            Error::Empty => "OPRA's answer has no headphone klang can read",
            Error::NotAllowed => "OPRA is not allowed",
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

/// What is taken of an answer at most.
#[derive(Clone, Copy)]
pub(crate) struct Limits {
    /// Unpacked.
    pub bytes: u64,
    /// The whole call, the body too.
    pub time: Duration,
}

pub struct Client {
    pub(crate) limits: Limits,
    address: String,
}

impl Client {
    pub fn new() -> Client {
        Client::at(ADDRESS)
    }

    /// A client of another address, e.g. a local server in a test.
    pub fn at(address: &str) -> Client {
        Client {
            limits: Limits {
                bytes: LIST_BYTES,
                time: FETCH_MOST,
            },
            address: address.to_string(),
        }
    }

    /// All headphones with their profiles. 1.2 MB over the wire: ask rarely.
    /// `allowed`: the person's yes as it stands, asked before connecting.
    pub fn fetch(&self, allowed: &dyn Fn() -> bool) -> Result<Vec<Headphone>, Error> {
        if !allowed() {
            return Err(Error::NotAllowed);
        }
        let reply = Agent::new().send(&Call {
            url: &self.address,
            query: &[],
            body: Body::None,
            bearer: "",
            header: Some(("User-Agent", AGENT)),
            timeout: Some(self.limits.time),
        })?;
        let status = reply.status().as_u16();
        if status != OK {
            return Err(Error::Status(status));
        }

        // The reader unpacks: the limit is on what comes out of it.
        let mut body = Limited {
            from: reply.into_body().into_reader(),
            left: self.limits.bytes,
            full: false,
        };
        let list = parse(BufReader::new(&mut body));

        match list {
            _ if body.full => Err(Error::TooLarge),
            Err(why) if klang_http::timed_out(&why) => Err(Error::TimedOut),
            Err(_) => Err(Error::Unreachable),
            Ok(list) if list.is_empty() => Err(Error::Empty),
            Ok(list) => Ok(list),
        }
    }
}

impl Default for Client {
    fn default() -> Client {
        Client::new()
    }
}

/// A reader that fails beyond so many bytes, and remembers that.
struct Limited<R> {
    from: R,
    left: u64,
    full: bool,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let count = self.from.read(to)?;
        if count as u64 > self.left {
            self.full = true;
            return Err(io::Error::other("limit"));
        }
        self.left -= count as u64;

        Ok(count)
    }
}
