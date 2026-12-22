//! The only place that talks HTTP. A trait over "send request, get status
//! and body", so the rest is tested without a server.

use std::io::Read;
use std::time::{Duration, Instant};

use ureq::http::Uri;
use ureq::http::uri::Scheme;

use crate::error::Error;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A download may take long as long as bytes keep coming.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Redirects that keep a request alive: moved, found, and their method-keeping forms.
const REDIRECTS: [u16; 4] = [301, 302, 307, 308];
const MAX_REDIRECTS: usize = 3;

pub(crate) struct Request {
    /// Without query.
    pub url: String,
    /// The parameters, sent as the body: a long song list does not fit in an address.
    pub form: Vec<(String, String)>,
    /// Whole call, redirects included; none waits as long as the body keeps arriving.
    pub timeout: Option<Duration>,
}

pub(crate) struct Reply {
    pub status: u16,
    /// Lower case, parameters included.
    pub content_type: String,
    pub body: Box<dyn Read + Send>,
}

pub(crate) trait Transport: Send + Sync {
    /// A POST of `request.form`.
    fn send(&self, request: &Request) -> Result<Reply, Error>;
}

pub(crate) struct Ureq {
    agent: ureq::Agent,
}

impl Ureq {
    pub fn new() -> Ureq {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            // Followed here: ureq would turn a redirected POST into a GET without body.
            .max_redirects(0)
            .build()
            .new_agent();

        Ureq { agent }
    }

    /// One POST of the form to `url`, in what is left until `end`; redirects come back as
    /// they are.
    fn post(
        &self,
        url: &str,
        request: &Request,
        end: Option<Instant>,
    ) -> Result<ureq::http::Response<ureq::Body>, Error> {
        let config = self.agent.post(url).config();
        let config = match end {
            Some(end) => {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(Error::TimedOut);
                }
                config.timeout_global(Some(left))
            }
            None => config.timeout_per_read(Some(IDLE_TIMEOUT)),
        };

        config
            .build()
            .send_form(request.form.iter().map(|(key, value)| (key, value)))
            .map_err(failure)
    }
}

/// `location` in full. What it leaves out comes from the address it answered: `//host/path`
/// lacks the scheme, `/path` the host too, `name` stands beside the path asked.
fn absolute(from: &Uri, location: &str) -> Option<String> {
    let scheme = from.scheme()?;
    let authority = from.authority()?;
    if location.starts_with("//") {
        return Some(format!("{scheme}:{location}"));
    }
    if location.starts_with('/') {
        return Some(format!("{scheme}://{authority}{location}"));
    }
    if location.contains("://") {
        return Some(location.to_string());
    }

    let folder = from.path().rsplit_once('/')?.0;
    Some(format!("{scheme}://{authority}{folder}/{location}"))
}

/// Where a redirected POST may be sent again, body and all. Only the same host, and never
/// from https down to http: the body holds the login. Example: `http://navi.lan/rest/ping`
/// with `https://navi.lan/rest/ping` in `Location`.
fn redirect_target(from: &str, location: &str) -> Option<String> {
    let from: Uri = from.parse().ok()?;
    let location = absolute(&from, location)?;
    let to: Uri = location.parse().ok()?;
    let same_host = from.host()?.eq_ignore_ascii_case(to.host()?);
    let safe_scheme = to.scheme() == Some(&Scheme::HTTPS) || to.scheme() == from.scheme();

    (same_host && safe_scheme).then_some(location)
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
    fn send(&self, request: &Request) -> Result<Reply, Error> {
        let end = request.timeout.map(|limit| Instant::now() + limit);
        let mut url = request.url.clone();
        let mut reply = self.post(&url, request, end)?;

        // A redirect that may not be followed stays the answer: the caller reports it.
        for _ in 0..MAX_REDIRECTS {
            let location = reply
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .filter(|_| REDIRECTS.contains(&reply.status().as_u16()));
            let Some(next) = location.and_then(|to| redirect_target(&url, to)) else {
                break;
            };

            url = next;
            reply = self.post(&url, request, end)?;
        }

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

#[cfg(test)]
mod tests;
