//! How klang asks its servers: the address check, time limits, redirects. Knows no server
//! and no answer's meaning; the clients (Navidrome, AudioMuse-AI, Radio Browser) ask through
//! it, `klang-live` for stations (`Agent::stream`) and `klang-presets` for its archives
//! (`Agent::download`).
//!
//! ```text
//!  Agent::send(Call) ──▶ POST http://navi.lan/rest/ping
//!                    ◀── 301 https://navi.lan/rest/ping     same host: asked again, whole
//!                    ──▶ POST https://navi.lan/rest/ping
//! ```
//! Without an answer, `deliver` also says whether the request surely never arrived.

use std::time::{Duration, Instant};

use ureq::RequestBuilder;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::http::uri::Scheme;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{ConnectionDetails, Connector, DefaultConnector, NextTimeout};

mod reach;
#[cfg(feature = "testing")]
pub mod testing;
#[cfg(test)]
mod tests;

pub use reach::is_public;

/// Where a redirect from an address to a `Location` may lead; none: not followed.
type Target = fn(&str, &str) -> Option<String>;

pub type Response = ureq::http::Response<ureq::Body>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A download may take long as long as bytes keep coming.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Redirects that keep a request alive: moved, found, and their method-keeping forms.
const REDIRECTS: [u16; 4] = [301, 302, 307, 308];
const MAX_REDIRECTS: usize = 3;
/// Asks a station to put its titles between the audio.
const ICY_HEADER: &str = "Icy-MetaData";
const ICY_WANTED: &str = "1";
const HTTP_PORT: u16 = 80;
const HTTPS_PORT: u16 = 443;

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
            ureq::Error::Other(why) => why
                .downcast::<Unconnected>()
                .map_or(Failure::Unreachable, |why| why.0.into()),
            _ => Failure::Unreachable,
        }
    }
}

/// Whether a request that brought no answer may have reached a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// Surely not: sending it again cannot do a thing twice.
    Never,
    /// It may have, and only the answer is missing.
    Maybe,
}

/// A failure before a connection stood: no request can have left. The same words later
/// ("host unreachable", a time limit) say nothing of what already went out, so the step
/// that failed is marked, not the kind of error read.
#[derive(Debug)]
struct Unconnected(ureq::Error);

impl Unconnected {
    fn mark(why: ureq::Error) -> ureq::Error {
        ureq::Error::Other(Box::new(Unconnected(why)))
    }
}

impl std::fmt::Display for Unconnected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Unconnected {}

fn arrival(error: &ureq::Error) -> Arrival {
    match error {
        ureq::Error::Other(why) if why.is::<Unconnected>() => Arrival::Never,
        _ => Arrival::Maybe,
    }
}

/// Marks what fails as a name is looked up.
#[derive(Debug)]
struct Named<R>(R);

impl<R: Resolver> Resolver for Named<R> {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout);

        found.map_err(Unconnected::mark)
    }
}

/// Marks what fails as a connection is made: TCP to each address, a proxy, the handshake of
/// TLS. A connection kept from before does not pass here.
#[derive(Debug)]
struct Connecting<C>(C);

impl<C: Connector> Connector for Connecting<C> {
    type Out = C::Out;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<()>,
    ) -> Result<Option<C::Out>, ureq::Error> {
        let made = self.0.connect(details, chained);

        made.map_err(Unconnected::mark)
    }
}

/// Whether reading an answer's body failed as its time ran out: not every such error has
/// the kind `TimedOut`, ureq wraps its own in `Other`.
pub fn timed_out(why: &std::io::Error) -> bool {
    let inner = why.get_ref().and_then(|inner| inner.downcast_ref());

    why.kind() == std::io::ErrorKind::TimedOut || matches!(inner, Some(ureq::Error::Timeout(_)))
}

/// What a public stream is asked for besides its bytes. Nothing here can hold a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Plain,
    /// The titles between the audio, as Icecast and Shoutcast send them (ICY).
    Titles,
}

/// Where a request may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Anywhere, also into the person's own network: addresses the person typed, or their
    /// own server gave.
    Anywhere,
    /// Only out to the internet: addresses anyone may have written.
    Outside,
}

/// What a request carries: one without a body is a GET, `Put` a PUT, the others a POST.
#[derive(Clone, Copy)]
pub enum Body<'a> {
    None,
    Form(&'a [(String, String)]),
    Json(&'a str),
    /// JSON, to replace what is there.
    Put(&'a str),
}

pub struct Call<'a> {
    /// Without query.
    pub url: &'a str,
    pub query: &'a [(String, String)],
    pub body: Body<'a>,
    /// Sent as a bearer token; empty sends none.
    pub bearer: &'a str,
    /// One more header, name and value: a server with a sign-in of its own.
    pub header: Option<(&'a str, &'a str)>,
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
    reach: Reach,
}

impl Default for Agent {
    fn default() -> Agent {
        Agent::new()
    }
}

impl Agent {
    pub fn new() -> Agent {
        Agent::reaching(Reach::Anywhere)
    }

    pub fn reaching(reach: Reach) -> Agent {
        Agent::resolving(reach, DefaultResolver::default())
    }

    fn resolving(reach: Reach, resolver: impl Resolver) -> Agent {
        Agent::connecting(reach, resolver, DefaultConnector::default())
    }

    fn connecting(reach: Reach, resolver: impl Resolver, connector: impl Connector) -> Agent {
        let connector = Connecting(connector);
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            // Followed here: ureq would turn a redirected POST into a GET without body and
            // leave the token out.
            .max_redirects(0);
        let agent = match reach {
            Reach::Anywhere => ureq::Agent::with_parts(config.build(), connector, Named(resolver)),
            // No proxy: it would resolve the name itself, unseen.
            Reach::Outside => ureq::Agent::with_parts(
                config.proxy(None).build(),
                connector,
                Named(reach::Outside::new(resolver)),
            ),
        };

        Agent { agent, reach }
    }

    /// The answer, whatever its status. A redirect that may not be followed is the answer
    /// too: the caller reports it.
    pub fn send(&self, call: &Call) -> Result<Response, Failure> {
        self.deliver(call).map_err(|(why, _)| why)
    }

    /// As `send`, saying of a failure whether the request may have arrived.
    pub fn deliver(&self, call: &Call) -> Result<Response, (Failure, Arrival)> {
        self.follow(call, redirect_target).map(|(reply, _)| reply)
    }

    /// A GET for something public, e.g. a radio station: unlike `send` it follows redirects
    /// to any server, so it carries no token, no header of the caller's choosing, and takes
    /// no password of the address along. Gives the answer and the address it came from.
    /// The body may arrive for as long as bytes keep coming.
    pub fn stream(&self, url: &str, ask: Ask) -> Result<(Response, String), Failure> {
        let header = (ask == Ask::Titles).then_some((ICY_HEADER, ICY_WANTED));
        let call = Call {
            url,
            query: &[],
            body: Body::None,
            bearer: "",
            header,
            timeout: None,
        };

        self.follow(&call, public_target).map_err(|(why, _)| why)
    }

    /// A GET for a public file that must not be swapped on the way: as `stream`, but a
    /// redirect is followed only to https.
    pub fn download(&self, url: &str) -> Result<(Response, String), Failure> {
        let call = Call {
            url,
            query: &[],
            body: Body::None,
            bearer: "",
            header: None,
            timeout: None,
        };

        self.follow(&call, secure_target).map_err(|(why, _)| why)
    }

    /// Where a request to `url` ends up, asked without any secret: whoever is about to send
    /// a password can send it there at once, instead of over http first.
    /// Example: `http://navi.lan/login` gives `https://navi.lan/login` and the status there.
    /// None: it leads where a request may not follow, or in circles.
    pub fn destination(
        &self,
        url: &str,
        timeout: Duration,
    ) -> Result<Option<(String, u16)>, Failure> {
        let call = Call {
            url,
            query: &[],
            body: Body::None,
            bearer: "",
            header: None,
            timeout: Some(timeout),
        };

        let followed = self.follow(&call, redirect_target);
        let (reply, end) = followed.map_err(|(why, _)| why)?;

        let status = reply.status();

        Ok((!status.is_redirection()).then(|| (end, status.as_u16())))
    }

    /// The last answer and the address it came from.
    fn follow(
        &self,
        call: &Call,
        target: Target,
    ) -> Result<(Response, String), (Failure, Arrival)> {
        let end = call.timeout.map(|limit| Instant::now() + limit);
        let mut url = call.url.to_string();
        let mut reply = self.ask(&url, call.query, call, end)?;

        for _ in 0..MAX_REDIRECTS {
            let location = reply
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .filter(|_| REDIRECTS.contains(&reply.status().as_u16()));
            let Some(next) = location.and_then(|to| target(&url, to)) else {
                break;
            };

            url = next;
            // The new address already holds the query.
            // The request before it did arrive.
            let again = self.ask(&url, &[], call, end);
            reply = again.map_err(|(why, _)| (why, Arrival::Maybe))?;
        }

        Ok((reply, url))
    }

    /// One request to `url`, in what is left until `end`; redirects come back as they are.
    fn ask(
        &self,
        url: &str,
        query: &[(String, String)],
        call: &Call,
        end: Option<Instant>,
    ) -> Result<Response, (Failure, Arrival)> {
        if self.reach == Reach::Outside && !is_public(url) {
            return Err((Failure::BadUrl, Arrival::Never));
        }
        let unsent = |why| (why, Arrival::Never);

        let answer = match call.body {
            Body::None => prepared(self.agent.get(url), query, call, end)
                .map_err(unsent)?
                .call(),
            Body::Form(form) => prepared(self.agent.post(url), query, call, end)
                .map_err(unsent)?
                .send_form(form.iter().map(|(key, value)| (key, value))),
            Body::Json(json) => prepared(self.agent.post(url), query, call, end)
                .map_err(unsent)?
                .content_type("application/json")
                .send(json),
            Body::Put(json) => prepared(self.agent.put(url), query, call, end)
                .map_err(unsent)?
                .content_type("application/json")
                .send(json),
        };

        answer.map_err(|why| {
            let got = arrival(&why);
            (why.into(), got)
        })
    }
}

/// Time limit, token, header and query on a request.
fn prepared<B>(
    request: RequestBuilder<B>,
    query: &[(String, String)],
    call: &Call,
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
    let request = match call.header {
        Some((name, value)) => request.header(name, value),
        None => request,
    };
    if call.bearer.is_empty() {
        return Ok(request);
    }

    Ok(request.header("Authorization", format!("Bearer {}", call.bearer)))
}

/// `location` in full. What it leaves out comes from the address it answered: `//host/path`
/// lacks the scheme, `/path` the host too, `?query` the path, `name` stands beside the path
/// asked.
fn absolute(from: &Uri, location: &str) -> Option<String> {
    if location.contains("://") && !location.starts_with(['/', '?', '.']) {
        return tidied(location);
    }

    let scheme = from.scheme()?;
    if location.starts_with("//") {
        return tidied(&format!("{scheme}:{location}"));
    }

    let server = format!("{scheme}://{}", from.authority()?);
    if location.starts_with('/') {
        return tidied(&format!("{server}{location}"));
    }
    if location.starts_with('?') {
        return Some(format!("{server}{}{location}", from.path()));
    }

    let folder = from.path().rsplit_once('/')?.0;
    tidied(&format!("{server}{folder}/{location}"))
}

/// The address with `.` and `..` in its path worked out, which a server need not do.
/// Example: `http://nas/api/../muse/x?n=1` is `http://nas/muse/x?n=1`.
fn tidied(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once("://")?;
    let (rest, query) = rest.split_at(rest.find(['?', '#']).unwrap_or(rest.len()));
    let (server, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));

    let mut kept: Vec<&str> = Vec::new();
    for step in path.split('/').skip(1) {
        match step {
            "." => {}
            ".." => {
                kept.pop();
            }
            _ => kept.push(step),
        }
    }
    // `a/..` names the folder: its slash stays.
    if path.ends_with("/.") || path.ends_with("/..") {
        kept.push("");
    }

    Some(format!("{scheme}://{server}/{}{query}", kept.join("/")))
}

fn port(address: &Uri) -> Option<u16> {
    let usual = match address.scheme()? {
        scheme if *scheme == Scheme::HTTPS => HTTPS_PORT,
        _ => HTTP_PORT,
    };

    Some(address.port_u16().unwrap_or(usual))
}

/// Where a public stream goes on: to any server over http or https, also from https to
/// http (many stations are http only, and nothing secret goes along). A login typed into the
/// address stays behind once the server changes or the way gets readable.
fn public_target(from: &str, location: &str) -> Option<String> {
    let from: Uri = from.parse().ok()?;
    let location = absolute(&from, location)?;
    let to: Uri = location.parse().ok()?;
    let scheme = to.scheme()?;
    if *scheme != Scheme::HTTP && *scheme != Scheme::HTTPS {
        return None;
    }

    let same_host = from.host()?.eq_ignore_ascii_case(to.host()?);
    let same_door = to.scheme() == from.scheme() && port(&to) == port(&from);
    let safer = from.scheme() == Some(&Scheme::HTTP) && *scheme == Scheme::HTTPS;
    if same_host && (same_door || safer) {
        return Some(location);
    }

    Some(without_login(&location))
}

/// Where a download may be sent on: anywhere public, but only over https.
fn secure_target(from: &str, location: &str) -> Option<String> {
    let to = public_target(from, location)?;
    let parsed: Uri = to.parse().ok()?;
    (parsed.scheme() == Some(&Scheme::HTTPS)).then_some(to)
}

/// `http://user:password@host/path` as `http://host/path`.
fn without_login(address: &str) -> String {
    let Some((scheme, rest)) = address.split_once("://") else {
        return address.to_string();
    };
    let (server, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = server.rsplit_once('@').map_or(server, |(_, host)| host);

    format!("{scheme}://{host}{path}")
}

/// Where a redirected request may be sent again, login and all: to the same host and port,
/// since another port is another service, or from http to https on that host, whatever the
/// port; never back. Example: `http://navi.lan/rest/ping` with
/// `https://navi.lan/rest/ping` in `Location`.
fn redirect_target(from: &str, location: &str) -> Option<String> {
    let from: Uri = from.parse().ok()?;
    let location = absolute(&from, location)?;
    let to: Uri = location.parse().ok()?;

    let same_host = from.host()?.eq_ignore_ascii_case(to.host()?);
    let same_door = to.scheme() == from.scheme() && port(&to) == port(&from);
    let safer = from.scheme() == Some(&Scheme::HTTP) && to.scheme() == Some(&Scheme::HTTPS);

    (same_host && (same_door || safer)).then_some(location)
}
