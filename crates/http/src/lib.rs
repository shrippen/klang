//! How klang asks its servers: the address check, time limits, redirects. Knows no server
//! and no answer's meaning; both clients (Navidrome, AudioMuse-AI) ask through it.
//!
//! ```text
//!  Agent::send(Call) ──▶ POST http://navi.lan/rest/ping
//!                    ◀── 301 https://navi.lan/rest/ping     same host: asked again, whole
//!                    ──▶ POST https://navi.lan/rest/ping
//! ```

use std::time::{Duration, Instant};

use ureq::RequestBuilder;
use ureq::http::Uri;
use ureq::http::uri::Scheme;

#[cfg(feature = "testing")]
pub mod testing;
#[cfg(test)]
mod tests;

pub type Response = ureq::http::Response<ureq::Body>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A download may take long as long as bytes keep coming.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Redirects that keep a request alive: moved, found, and their method-keeping forms.
const REDIRECTS: [u16; 4] = [301, 302, 307, 308];
const MAX_REDIRECTS: usize = 3;

/// Why there is no answer. Never the address: it may be private.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Unreachable,
    TimedOut,
    BadUrl,
}

impl From<ureq::Error> for Failure {
    fn from(error: ureq::Error) -> Failure {
        match error {
            ureq::Error::Timeout(_) => Failure::TimedOut,
            ureq::Error::BadUri(_) => Failure::BadUrl,
            _ => Failure::Unreachable,
        }
    }
}

/// What a request carries; one with a body is a POST, one without a GET.
#[derive(Clone, Copy)]
pub enum Body<'a> {
    None,
    Form(&'a [(String, String)]),
    Json(&'a str),
}

pub struct Call<'a> {
    /// Without query.
    pub url: &'a str,
    pub query: &'a [(String, String)],
    pub body: Body<'a>,
    /// Sent as a bearer token; empty sends none.
    pub bearer: &'a str,
    /// Whole call, redirects included; none waits as long as the body keeps arriving.
    pub timeout: Option<Duration>,
}

/// The server's address as typed, without the slash at its end; it must name http or https.
pub fn base(address: &str) -> Result<String, Failure> {
    let address = address.trim();
    if !(address.starts_with("http://") || address.starts_with("https://")) {
        return Err(Failure::BadUrl);
    }

    Ok(address.trim_end_matches('/').to_string())
}

pub struct Agent {
    agent: ureq::Agent,
}

impl Default for Agent {
    fn default() -> Agent {
        Agent::new()
    }
}

impl Agent {
    pub fn new() -> Agent {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            // Followed here: ureq would turn a redirected POST into a GET without body and
            // leave the token out.
            .max_redirects(0)
            .build()
            .new_agent();

        Agent { agent }
    }

    /// The answer, whatever its status. A redirect that may not be followed is the answer
    /// too: the caller reports it.
    pub fn send(&self, call: &Call) -> Result<Response, Failure> {
        let end = call.timeout.map(|limit| Instant::now() + limit);
        let mut url = call.url.to_string();
        let mut reply = self.ask(&url, call.query, call, end)?;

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
            // The new address already holds the query.
            reply = self.ask(&url, &[], call, end)?;
        }

        Ok(reply)
    }

    /// One request to `url`, in what is left until `end`; redirects come back as they are.
    fn ask(
        &self,
        url: &str,
        query: &[(String, String)],
        call: &Call,
        end: Option<Instant>,
    ) -> Result<Response, Failure> {
        let answer = match call.body {
            Body::None => prepared(self.agent.get(url), query, call.bearer, end)?.call(),
            Body::Form(form) => prepared(self.agent.post(url), query, call.bearer, end)?
                .send_form(form.iter().map(|(key, value)| (key, value))),
            Body::Json(json) => prepared(self.agent.post(url), query, call.bearer, end)?
                .content_type("application/json")
                .send(json),
        };

        Ok(answer?)
    }
}

/// Time limit, token and query on a request.
fn prepared<B>(
    request: RequestBuilder<B>,
    query: &[(String, String)],
    bearer: &str,
    end: Option<Instant>,
) -> Result<RequestBuilder<B>, Failure> {
    let config = request.config();
    let config = match end {
        Some(end) => {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Failure::TimedOut);
            }
            config.timeout_global(Some(left))
        }
        None => config.timeout_per_read(Some(IDLE_TIMEOUT)),
    };

    let request = config
        .build()
        .query_pairs(query.iter().map(|(key, value)| (key, value)));
    if bearer.is_empty() {
        return Ok(request);
    }

    Ok(request.header("Authorization", format!("Bearer {bearer}")))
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

/// Where a redirected request may be sent again, login and all. Only the same host, and
/// never from https down to http. Example: `http://navi.lan/rest/ping` with
/// `https://navi.lan/rest/ping` in `Location`.
fn redirect_target(from: &str, location: &str) -> Option<String> {
    let from: Uri = from.parse().ok()?;
    let location = absolute(&from, location)?;
    let to: Uri = location.parse().ok()?;
    let same_host = from.host()?.eq_ignore_ascii_case(to.host()?);
    let safe_scheme = to.scheme() == Some(&Scheme::HTTPS) || to.scheme() == from.scheme();

    (same_host && safe_scheme).then_some(location)
}
