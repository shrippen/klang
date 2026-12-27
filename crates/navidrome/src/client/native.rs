//! Navidrome's own API, for what Subsonic cannot: the rules of smart playlists.
//!
//! ```text
//!  POST /auth/login {username, password}          ──▶ {token}
//!  GET|POST|PUT /api/playlist…                        x-nd-authorization: Bearer <token>
//!                                                 ◀── maybe a newer token in the same header
//! ```
//! Signing in waits until rules are asked for; a token that no longer counts is renewed
//! once. Password and token stay in memory: no log, no error text, no `Debug`, no file.

use std::io::Read;
use std::time::Duration;

use klang_http::{Body, Call};
use serde::Deserialize;
use serde_json::{Value, json};

use super::Client;
use crate::error::Error;
use crate::rules::Rules;

const TOKEN_HEADER: &str = "x-nd-authorization";
const LOGIN_PATH: &str = "/auth/login";
const PLAYLISTS_PATH: &str = "/api/playlist";
const TIMEOUT: Duration = Duration::from_secs(15);
const HTTP_UNAUTHORIZED: u16 = 401;
const HTTP_NOT_FOUND: u16 = 404;
const HTTP_OK: std::ops::RangeInclusive<u16> = 200..=299;
const MAX_ANSWER: u64 = 1024 * 1024;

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

enum Way<'a> {
    Get,
    Post(&'a str),
    Put(&'a str),
}

impl Client {
    /// Signs in if that has not happened: the editor says at once if it cannot.
    pub fn check_rules_access(&self) -> Result<(), Error> {
        self.token().map(|_| ())
    }

    pub fn smart_list(&self, id: &str) -> Result<SmartList, Error> {
        let body = self.api(&format!("{PLAYLISTS_PATH}/{id}"), Way::Get)?;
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
        let body = self.api(PLAYLISTS_PATH, Way::Post(&list))?;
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
        self.api(&format!("{PLAYLISTS_PATH}/{id}"), Way::Put(&list))?;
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
    fn api(&self, path: &str, way: Way) -> Result<Vec<u8>, Error> {
        let token = self.token()?;
        match self.ask(path, &way, &token) {
            Err(Error::Auth) => {
                self.forget(&token);
                let token = self.token()?;
                self.ask(path, &way, &token)
            }
            answer => answer,
        }
    }

    /// The token held, or a new one.
    fn token(&self) -> Result<String, Error> {
        // Held over the sign-in: two asks at once sign in once.
        let mut held = self.held();
        if let Some(token) = held.as_ref() {
            return Ok(token.clone());
        }

        let inner = &self.inner;
        let login = json!({"username": inner.user, "password": inner.password}).to_string();
        let (body, _) = self.request(LOGIN_PATH, &Way::Post(&login), None)?;
        let answer: Value = serde_json::from_slice(&body).map_err(|_| Error::Malformed)?;
        let token = answer["token"]
            .as_str()
            .ok_or(Error::Malformed)?
            .to_string();
        *held = Some(token.clone());

        Ok(token)
    }

    /// Drops `token`, unless another call has renewed it meanwhile.
    fn forget(&self, token: &str) {
        let mut held = self.held();
        if held.as_deref() == Some(token) {
            *held = None;
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        let token = &self.inner.token;
        token
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn ask(&self, path: &str, way: &Way, token: &str) -> Result<Vec<u8>, Error> {
        let (body, renewed) = self.request(path, way, Some(token))?;
        if let Some(renewed) = renewed {
            *self.held() = Some(renewed);
        }

        Ok(body)
    }

    /// Sends one request; the body and, if the server sent one along, a newer token. The
    /// server's error text is left out: it may repeat what was sent.
    fn request(
        &self,
        path: &str,
        way: &Way,
        token: Option<&str>,
    ) -> Result<(Vec<u8>, Option<String>), Error> {
        let url = format!("{}{path}", self.inner.base);
        let bearer = token.map(|token| format!("Bearer {token}"));
        let body = match way {
            Way::Get => Body::None,
            Way::Post(json) => Body::Json(json),
            Way::Put(json) => Body::Put(json),
        };
        let reply = self.inner.agent.send(&Call {
            url: &url,
            query: &[],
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
        let mut reader = reply.into_body().into_reader().take(MAX_ANSWER);
        reader
            .read_to_end(&mut body)
            .map_err(|_| Error::Unreachable)?;

        Ok((body, renewed))
    }
}

#[cfg(test)]
mod tests;
