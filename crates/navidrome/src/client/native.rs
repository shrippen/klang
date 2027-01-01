//! Navidrome's own API, for what Subsonic cannot: the rules of smart playlists, and when each
//! song was heard (`native/listens.rs`); and many songs at once (`native/songs.rs`).
//!
//! ```text
//!  GET  /auth/login                               only over http, without a secret:
//!                                                 ◀── maybe 301 to https, used from then on
//!  POST /auth/login {username, password}          ──▶ {token}
//!  GET|POST|PUT /api/playlist…, GET /api/scrobble|song    x-nd-authorization: Bearer <token>
//!                                                 ◀── maybe a newer token in the same header
//! ```
//! Signing in waits until rules or the history are asked for; a token that no longer counts is renewed
//! once. Password and token stay in memory: no log, no error text, no `Debug`, no file.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use klang_http::{Body, Call};
use serde::Deserialize;
use serde_json::{Value, json};

use super::Client;
use crate::error::Error;
use crate::rules::Rules;

mod listens;
mod songs;

pub use listens::Scrobbled;

const TOKEN_HEADER: &str = "x-nd-authorization";
const LOGIN_PATH: &str = "/auth/login";
const PING_PATH: &str = "/rest/ping";
const PLAYLISTS_PATH: &str = "/api/playlist";
const TIMEOUT: Duration = Duration::from_secs(15);
const INSECURE: &str = "http://";
const SECURE: &str = "https://";
const HTTP_UNAUTHORIZED: u16 = 401;
const HTTP_NOT_FOUND: u16 = 404;
const HTTP_OK: std::ops::RangeInclusive<u16> = 200..=299;
const MAX_ANSWER: u64 = 1024 * 1024;
/// Of a bundle of songs, which come with their lyrics and tags.
const MAX_SONGS: u64 = 16 * 1024 * 1024;

/// A playlist as the rules editor sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartList {
    pub name: String,
    /// None: klang cannot express them, or the server writes them anew from a file.
    pub rules: Option<Rules>,
}

/// A playlist as `/api/playlist/<id>` gives it, as far as it is read.
#[derive(Default, Deserialize)]
#[serde(default)]
struct RawList {
    name: String,
    rules: Value,
    /// Read from a file of the library (`.nsp`), which would win over a change.
    path: String,
    sync: bool,
}

#[derive(Deserialize)]
struct RawId {
    id: String,
}

/// A sign-in that counts: where, and the token it gave.
#[derive(Clone)]
pub(super) struct Session {
    base: String,
    token: String,
}

/// What a sign-in of klang's own is for. Over http each needs the person's yes: a yes for
/// the plays covers the rules too, one for the rules covers nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInFor {
    /// Playlists by rules.
    Rules,
    /// Reading the list of plays and their songs.
    Plays,
}

/// The address the person allows a sign-in over http at, for a purpose; empty: none.
pub type Consent = Arc<dyn Fn(SignInFor) -> String + Send + Sync>;

/// Whether others in the network can read what is sent to `base`.
fn is_plain(base: &str) -> bool {
    base.to_ascii_lowercase().starts_with(INSECURE)
}

/// Whether `base` is this computer: what is sent there crosses no network.
fn is_here(base: &str) -> bool {
    let rest = base.split_once("://").map_or(base, |(_, rest)| rest);
    let host = rest.split('/').next().unwrap_or_default();
    // `[::1]:4533`, `127.0.0.1:4533`, `localhost`
    let host = match host.strip_prefix('[') {
        Some(six) => six.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };

    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

enum Way<'a> {
    Get,
    Post(&'a str),
    Put(&'a str),
    /// A `Get` with a query, whose answer may be large.
    Find(&'a [(String, String)]),
}

impl Client {
    /// From now on `consent` is asked where the person allows a sign-in over http, right
    /// before each. Set once; without it none is allowed.
    pub fn follow_consent(&self, consent: Consent) {
        let _ = self.inner.consent.set(consent);
    }

    /// Whether others in the network can read what goes to this server.
    pub fn is_readable(&self) -> bool {
        is_plain(&self.inner.base) && !is_here(&self.inner.base)
    }

    /// The address over https the server itself leads to from its http one, if it answers
    /// there. Asked without a secret.
    pub fn secure_base(&self) -> Option<String> {
        let asked = format!("{}{PING_PATH}", self.inner.base);
        let (end, status) = self.inner.agent.destination(&asked, TIMEOUT).ok()??;
        let base = end.strip_suffix(PING_PATH)?;

        (base.starts_with(SECURE) && HTTP_OK.contains(&status)).then(|| base.to_string())
    }

    /// Whether the person allows a readable sign-in for `purpose` at this server now.
    fn allowed(&self, purpose: SignInFor) -> bool {
        let Some(consent) = self.inner.consent.get() else {
            return false;
        };
        let here =
            |purpose| klang_http::base(&consent(purpose)).is_ok_and(|base| base == self.inner.base);

        here(SignInFor::Plays) || (purpose == SignInFor::Rules && here(SignInFor::Rules))
    }

    /// The address a sign-in would send the password to over http without a yes to that.
    /// A token another purpose signed in for does not stand in for the yes.
    pub fn login_needs_yes(&self, purpose: SignInFor) -> Result<Option<String>, Error> {
        let secure = |session: &Session| !is_plain(&session.base);
        if self.allowed(purpose) || self.held().as_ref().is_some_and(secure) {
            return Ok(None);
        }

        match self.safest_base(purpose) {
            Ok(_) => Ok(None),
            Err(Error::PlainLogin) => Ok(Some(self.inner.base.clone())),
            Err(why) => Err(why),
        }
    }

    /// Signs in if that has not happened: the editor says at once if it cannot.
    pub fn check_rules_access(&self) -> Result<(), Error> {
        self.session(SignInFor::Rules).map(|_| ())
    }

    pub fn smart_list(&self, id: &str) -> Result<SmartList, Error> {
        let body = self.api(
            &format!("{PLAYLISTS_PATH}/{id}"),
            Way::Get,
            SignInFor::Rules,
        )?;
        let raw: RawList = serde_json::from_slice(&body).map_err(|_| Error::Malformed)?;
        let from_file = raw.sync || !raw.path.is_empty();
        let rules = Rules::from_native(&raw.rules).filter(|_| !from_file);

        Ok(SmartList {
            name: raw.name,
            rules,
        })
    }

    /// A new smart playlist; its id.
    pub fn create_smart(&self, name: &str, rules: &Rules) -> Result<String, Error> {
        let native = rules.to_native().ok_or(Error::BadRules)?;
        let list = json!({"name": name, "public": false, "rules": native}).to_string();
        let body = self.api(PLAYLISTS_PATH, Way::Post(&list), SignInFor::Rules)?;
        let made: RawId = serde_json::from_slice(&body).map_err(|_| Error::Malformed)?;
        self.fill(&made.id);

        Ok(made.id)
    }

    /// Writes name and rules; refused for a playlist whose rules klang cannot express.
    pub fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error> {
        let native = rules.to_native().ok_or(Error::BadRules)?;
        // Read anew: what was opened may have been changed elsewhere since.
        if self.smart_list(id)?.rules.is_none() {
            return Err(Error::ForeignRules);
        }
        let list = json!({"name": name, "rules": native}).to_string();
        self.api(
            &format!("{PLAYLISTS_PATH}/{id}"),
            Way::Put(&list),
            SignInFor::Rules,
        )?;
        self.fill(id);

        Ok(())
    }

    /// Navidrome fills a list when it is read: read once, so that the lists count its songs.
    /// The rules are written whether this works or not.
    fn fill(&self, id: &str) {
        if let Err(error) = self.playlist(id) {
            log::warn!("a smart playlist is not filled yet: {error}");
        }
    }

    /// One call with the token; signs in anew once if it no longer counts.
    fn api(&self, path: &str, way: Way, purpose: SignInFor) -> Result<Vec<u8>, Error> {
        let session = self.session(purpose)?;
        match self.ask(path, &way, &session) {
            Err(Error::Auth) => {
                self.forget(&session.token);
                let session = self.session(purpose)?;
                self.ask(path, &way, &session)
            }
            answer => answer,
        }
    }

    /// The sign-in held, or a new one.
    fn session(&self, purpose: SignInFor) -> Result<Session, Error> {
        // Held over the sign-in: two asks at once sign in once.
        let mut held = self.held();
        if let Some(session) = held.as_ref() {
            if is_plain(&session.base) && !self.allowed(purpose) {
                return Err(Error::PlainLogin);
            }
            return Ok(session.clone());
        }

        let inner = &self.inner;
        let base = self.safest_base(purpose)?;
        let login = json!({"username": inner.user, "password": inner.password}).to_string();
        let (body, _) = self
            .request(&base, LOGIN_PATH, &Way::Post(&login), None)
            // Apart from a missing address behind the sign-in, which an older server has.
            .map_err(|why| match why {
                Error::NotFound => Error::NoLogin,
                other => other,
            })?;
        let answer: Value = serde_json::from_slice(&body).map_err(|_| Error::Malformed)?;
        let token = answer["token"]
            .as_str()
            .ok_or(Error::Malformed)?
            .to_string();
        let session = Session { base, token };
        *held = Some(session.clone());

        Ok(session)
    }

    /// The server's address, the one over https if it leads there: the password goes out in
    /// clear, so not to the http address first, and to one that stays on http only after a yes.
    fn safest_base(&self, purpose: SignInFor) -> Result<String, Error> {
        let inner = &self.inner;
        if !is_plain(&inner.base) {
            return Ok(inner.base.clone());
        }

        let asked = format!("{}{LOGIN_PATH}", inner.base);
        let end = inner.agent.destination(&asked, TIMEOUT)?;
        // Led anywhere but to a sign-in: whoever answers there gets no password.
        let (end, status) = end.ok_or(Error::LedAway)?;
        let base = end.strip_suffix(LOGIN_PATH).ok_or(Error::LedAway)?;
        // Nothing to sign in at: no yes is asked for, no password sent.
        if status == HTTP_NOT_FOUND {
            return Err(Error::NoLogin);
        }
        if is_plain(base) && !self.allowed(purpose) {
            return Err(Error::PlainLogin);
        }

        Ok(base.to_string())
    }

    /// Drops `token`, unless another call has renewed it meanwhile.
    fn forget(&self, token: &str) {
        let mut held = self.held();
        if held.as_ref().is_some_and(|session| session.token == token) {
            *held = None;
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Option<Session>> {
        let token = &self.inner.token;
        token
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn ask(&self, path: &str, way: &Way, session: &Session) -> Result<Vec<u8>, Error> {
        let (body, renewed) = self.request(&session.base, path, way, Some(&session.token))?;
        if let Some(token) = renewed {
            let base = session.base.clone();
            *self.held() = Some(Session { base, token });
        }

        Ok(body)
    }

    /// Sends one request; the body and, if the server sent one along, a newer token. The
    /// server's error text is left out: it may repeat what was sent.
    fn request(
        &self,
        base: &str,
        path: &str,
        way: &Way,
        token: Option<&str>,
    ) -> Result<(Vec<u8>, Option<String>), Error> {
        let url = format!("{base}{path}");
        let bearer = token.map(|token| format!("Bearer {token}"));
        let body = match way {
            Way::Get | Way::Find(_) => Body::None,
            Way::Post(json) => Body::Json(json),
            Way::Put(json) => Body::Put(json),
        };
        let (query, most) = match way {
            Way::Find(query) => (*query, MAX_SONGS),
            _ => (&[][..], MAX_ANSWER),
        };
        let reply = self.inner.agent.send(&Call {
            url: &url,
            query,
            body,
            bearer: "",
            header: bearer.as_deref().map(|value| (TOKEN_HEADER, value)),
            timeout: Some(TIMEOUT),
        })?;

        match reply.status().as_u16() {
            status if HTTP_OK.contains(&status) => {}
            HTTP_UNAUTHORIZED => return Err(Error::Auth),
            HTTP_NOT_FOUND => return Err(Error::NotFound),
            status => return Err(Error::Status(status)),
        }
        let renewed = reply
            .headers()
            .get(TOKEN_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let mut body = Vec::new();
        let mut reader = reply.into_body().into_reader().take(most);
        reader
            .read_to_end(&mut body)
            .map_err(|_| Error::Unreachable)?;

        Ok((body, renewed))
    }
}

#[cfg(test)]
mod tests;
