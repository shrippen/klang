//! The only place that talks HTTP. A trait over "send request, get status
//! and body", so the rest is tested without a server.

use std::io::Read;
use std::time::Duration;

use crate::error::Error;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A download may take long as long as bytes keep coming.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) struct Request {
    /// Without query.
    pub url: String,
    pub query: Vec<(String, String)>,
    /// Whole call; none waits as long as the body keeps arriving.
    pub timeout: Option<Duration>,
}

pub(crate) struct Reply {
    pub status: u16,
    /// Lower case, parameters included.
    pub content_type: String,
    pub body: Box<dyn Read + Send>,
}

pub(crate) trait Transport: Send + Sync {
    fn get(&self, request: &Request) -> Result<Reply, Error>;
}

pub(crate) struct Ureq {
    agent: ureq::Agent,
}

impl Ureq {
    pub fn new() -> Ureq {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .build()
            .new_agent();

        Ureq { agent }
    }
}

/// `ureq` errors name the address; only the kind is kept.
fn failure(error: ureq::Error) -> Error {
    match error {
        ureq::Error::Timeout(_) => Error::TimedOut,
        ureq::Error::BadUri(_) => Error::BadUrl,
        _ => Error::Unreachable,
    }
}

impl Transport for Ureq {
    fn get(&self, request: &Request) -> Result<Reply, Error> {
        let config = self.agent.get(&request.url).config();
        let config = match request.timeout {
            Some(limit) => config.timeout_global(Some(limit)),
            None => config.timeout_per_read(Some(IDLE_TIMEOUT)),
        };
        let reply = config
            .build()
            .query_pairs(request.query.iter().map(|(key, value)| (key, value)))
            .call()
            .map_err(failure)?;

        let content_type = reply
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase();

        Ok(Reply {
            status: reply.status().as_u16(),
            content_type,
            body: Box::new(reply.into_body().into_reader()),
        })
    }
}
