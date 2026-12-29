//! Fetches the list: which servers there are, then all working stations from one of them,
//! with limits on size, time and number.

use std::fmt;
use std::io::{self, BufReader, Read};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use klang_http::{Agent, Body, Call, Response};
use serde::de::{Deserializer as _, IgnoredAny, SeqAccess, Visitor};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::error::Error;
use crate::record::Record;

/// Names the program and nothing about the person.
const AGENT: &str = concat!("klang/", env!("CARGO_PKG_VERSION"));
/// Where the servers are told, and the end every one of their names has
/// (<https://api.radio-browser.info>, "How to").
const ANY_SERVER: &str = "all.api.radio-browser.info";
const SERVER_END: &str = ".api.radio-browser.info";
const SERVERS_PATH: &str = "/json/servers";
const STATIONS_PATH: &str = "/json/stations";
const ASK_SERVERS: Duration = Duration::from_secs(10);
/// The whole fetch may take this long over all servers. A wait for the next part, which
/// `klang-http` gives up after 30 s, may run past it: together at most 300 s.
const FETCH_MOST: Duration = Duration::from_secs(270);
/// Twice and more what the list was in 2026 (83 MB, 70 000 stations).
const LIST_BYTES: u64 = 256 * 1024 * 1024;
const LIST_STATIONS: usize = 250_000;
/// Many times the largest entry of 2026 (9 kB). A larger one is left out.
const ENTRY_BYTES: u64 = 64 * 1024;
const SERVER_BYTES: u64 = 64 * 1024;
const OK: u16 = 200;

/// What is taken of an answer at most.
#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub bytes: u64,
    pub time: Duration,
    pub stations: usize,
    pub entry_bytes: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            bytes: LIST_BYTES,
            time: FETCH_MOST,
            stations: LIST_STATIONS,
            entry_bytes: ENTRY_BYTES,
        }
    }
}

#[derive(Default)]
pub struct Client {
    pub(crate) limits: Limits,
    /// Asked in place of Radio Browser's servers: tests.
    only: Option<String>,
}

impl Client {
    pub fn new() -> Client {
        Client::default()
    }

    /// A client of one server, e.g. a local one in a test.
    pub fn at(address: &str) -> Client {
        Client {
            only: Some(address.to_string()),
            ..Client::default()
        }
    }

    /// All stations that lately worked. Takes long and much: ask rarely.
    /// `allowed`: the person's yes as it stands, asked before each connection to a server
    /// (a redirect on the same host is part of it).
    pub fn fetch(&self, allowed: &dyn Fn() -> bool) -> Result<Vec<Record>, Error> {
        if !allowed() {
            return Err(Error::NotAllowed);
        }
        let agent = Agent::new();
        let until = Instant::now() + self.limits.time;

        first_answer(&agent, &self.bases(&agent), self.limits, until, allowed)
    }

    /// The servers to try, in an order that differs from run to run so none bears all.
    fn bases(&self, agent: &Agent) -> Vec<String> {
        if let Some(only) = &self.only {
            return vec![only.clone()];
        }

        let url = format!("https://{ANY_SERVER}{SERVERS_PATH}");
        let mut names = get(agent, &url, &[], Some(ASK_SERVERS))
            .and_then(|reply| read(reply, SERVER_BYTES))
            .map(|list| servers(&list))
            .unwrap_or_default();
        if names.is_empty() {
            names.push(ANY_SERVER.to_string());
        }
        let clock = SystemTime::now().duration_since(UNIX_EPOCH);
        let turn = clock.map_or(0, |d| d.subsec_nanos() as usize) % names.len();
        names.rotate_left(turn);

        names.iter().map(|name| format!("https://{name}")).collect()
    }
}

/// The list of the first of `bases` that gives one.
pub(crate) fn first_answer(
    agent: &Agent,
    bases: &[String],
    limits: Limits,
    until: Instant,
    allowed: &dyn Fn() -> bool,
) -> Result<Vec<Record>, Error> {
    let mut failed = Error::Unreachable;
    for base in bases {
        if Instant::now() >= until {
            return Err(Error::TimedOut);
        }
        if !allowed() {
            return Err(Error::NotAllowed);
        }
        match stations(agent, base, limits, until) {
            Ok(records) => return Ok(records),
            Err(why) => {
                log::warn!("radio list: {why}");
                failed = why;
            }
        }
    }

    Err(failed)
}

/// The server names of the answer to `/json/servers`, each once; only Radio Browser's own.
pub(crate) fn servers(list: &[u8]) -> Vec<String> {
    let entries: Vec<Value> = serde_json::from_slice(list).unwrap_or_default();
    let own = |name: &&str| {
        name.ends_with(SERVER_END)
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    };
    let mut names: Vec<String> = entries
        .iter()
        .filter_map(|entry| entry.get("name")?.as_str())
        .filter(own)
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();

    names
}

fn get(
    agent: &Agent,
    url: &str,
    query: &[(String, String)],
    timeout: Option<Duration>,
) -> Result<Response, Error> {
    let reply = agent.send(&Call {
        url,
        query,
        body: Body::None,
        bearer: "",
        header: Some(("User-Agent", AGENT)),
        timeout,
    })?;

    match reply.status().as_u16() {
        OK => Ok(reply),
        status => Err(Error::Status(status)),
    }
}

fn read(reply: Response, most: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    reply
        .into_body()
        .into_reader()
        .take(most)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unreachable)?;

    Ok(bytes)
}

fn stations(
    agent: &Agent,
    base: &str,
    limits: Limits,
    until: Instant,
) -> Result<Vec<Record>, Error> {
    let url = format!("{base}{STATIONS_PATH}");
    let query = [("hidebroken".to_string(), "true".to_string())];
    // No limit on the whole call: it would hold for a slow line too. `Limited` has one.
    let reply = get(agent, &url, &query, None)?;
    let body = Limited {
        from: reply.into_body().into_reader(),
        left: limits.bytes,
        until,
        why: None,
    };

    parse(body, limits)
}

/// A reader that ends after so many bytes or so long, and remembers why.
struct Limited<R> {
    from: R,
    left: u64,
    until: Instant,
    why: Option<Error>,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if Instant::now() > self.until {
            self.why = Some(Error::TimedOut);
        } else if self.left == 0 {
            self.why = Some(Error::TooLarge);
        }
        if self.why.is_some() {
            return Err(io::Error::other("limit"));
        }

        let most = usize::try_from(self.left).map_or(to.len(), |left| left.min(to.len()));
        let count = self.from.read(&mut to[..most])?;
        self.left = self.left.saturating_sub(count as u64);

        Ok(count)
    }
}

/// Takes the array entry by entry, so the answer is never held whole.
fn parse<R: Read>(mut body: Limited<R>, limits: Limits) -> Result<Vec<Record>, Error> {
    let parsed = {
        let mut json = serde_json::Deserializer::from_reader(BufReader::new(&mut body));
        json.deserialize_seq(Entries { limits })
    };

    match (parsed, body.why) {
        (_, Some(why)) => Err(why),
        (Err(_), None) => Err(Error::Malformed),
        (Ok(records), None) if records.is_empty() => Err(Error::Empty),
        (Ok(records), None) => Ok(records),
    }
}

struct Entries {
    limits: Limits,
}

impl<'de> Visitor<'de> for Entries {
    type Value = Vec<Record>;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a list of stations")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
        let mut records = Vec::new();
        while records.len() < self.limits.stations {
            // The text of one entry first, so a huge one is never built.
            let Some(entry) = entries.next_element::<Box<RawValue>>()? else {
                return Ok(records);
            };
            let entry = entry.get();
            if entry.len() as u64 > self.limits.entry_bytes {
                continue;
            }
            let value = serde_json::from_str::<Value>(entry).ok();
            records.extend(value.as_ref().and_then(Record::read));
        }
        // The rest is read past: a list left half read counts as broken.
        while entries.next_element::<IgnoredAny>()?.is_some() {}

        Ok(records)
    }
}
