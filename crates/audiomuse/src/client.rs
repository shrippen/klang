use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use klang_http::Agent;

use crate::error::Error;
use crate::http::{Method, Reply, Request, Transport};
use crate::wire::{self, Neighbour, Score, ServerPlan};

/// Quick lookups.
const QUICK_TIMEOUT: Duration = Duration::from_secs(8);
/// The first text search loads the model, which takes long.
const SEARCH_TIMEOUT: Duration = Duration::from_secs(35);
/// The smart-fade request answers fast.
const FADE_TIMEOUT: Duration = Duration::from_secs(30);
/// The server downloads and analyses both songs before it answers.
const TRANSITION_TIMEOUT: Duration = Duration::from_secs(90);
const HTTP_OK_FIRST: u16 = 200;
const HTTP_OK_LAST: u16 = 299;
const BAD_REQUEST: u16 = 400;
const UNAUTHORIZED: u16 = 401;
const FORBIDDEN: u16 = 403;
const NOT_FOUND: u16 = 404;
const UNAVAILABLE: u16 = 503;
const FIND_PATH: &str = "/api/find_path";
/// What `find_path` says of two ends that are one recording to it.
const SAME_SONG: &str = "cannot be the same";
/// Songs around the target that tell how close a path is to it.
const PATH_POOL: usize = 300;
/// A song id no library has, asked only to see whether the token is taken.
const TOKEN_PROBE_ID: &str = "klang-token-check";
/// Neighbours looked at per step of a path.
const PATH_NEIGHBOURS: usize = 25;

struct Inner {
    /// Address without trailing slash.
    base: String,
    token: String,
    transport: Box<dyn Transport>,
}

#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
    /// The longest any call may take, below its own timeout.
    limit: Option<Duration>,
}

type Query = Vec<(String, String)>;

fn pair(key: &str, value: &str) -> (String, String) {
    (key.to_string(), value.to_string())
}

impl Client {
    /// An empty token sends no bearer header.
    pub fn new(url: &str, token: &str) -> Result<Client, Error> {
        Client::with_transport(url, token, Box::new(Agent::new()))
    }

    pub(crate) fn with_transport(
        url: &str,
        token: &str,
        transport: Box<dyn Transport>,
    ) -> Result<Client, Error> {
        Ok(Client {
            inner: Arc::new(Inner {
                base: klang_http::base(url)?,
                token: token.trim().to_string(),
                transport,
            }),
            limit: None,
        })
    }

    /// The same client, its calls given up after `limit` at the latest.
    pub fn within(&self, limit: Duration) -> Client {
        Client {
            inner: self.inner.clone(),
            limit: Some(limit),
        }
    }

    pub fn health(&self) -> Result<(), Error> {
        self.get("/api/health", Vec::new(), QUICK_TIMEOUT)?;

        // The health check may not ask for the token; a song lookup does. An unknown
        // song is fine, a refused token is not.
        match self.scores(&[TOKEN_PROBE_ID.to_string()]) {
            Err(Error::Rejected) => Err(Error::Rejected),
            _ => Ok(()),
        }
    }

    /// The `count` songs closest in sound to `id`, closest first; none for a
    /// song it has not analysed.
    pub fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        let query = vec![pair("item_id", id), pair("n", &count.to_string())];
        let body = match self.get("/api/similar_tracks", query, QUICK_TIMEOUT) {
            Err(Error::Status(NOT_FOUND)) => return Ok(Vec::new()),
            answer => answer?,
        };

        wire::neighbours(&body)
    }

    /// Song ids whose sound matches a free-text description (CLAP).
    pub fn search_text(&self, text: &str, count: usize) -> Result<Vec<String>, Error> {
        let body = serde_json::json!({ "query": text, "limit": count }).to_string();
        let answer = self.send(
            Method::Post,
            "/api/clap/search",
            Vec::new(),
            Some(body),
            SEARCH_TIMEOUT,
        );
        let body = match answer {
            // Switched off, or an instance older than the call.
            Err(Error::Status(NOT_FOUND | BAD_REQUEST | UNAVAILABLE)) => {
                return Err(Error::NotOffered);
            }
            answer => answer?,
        };

        wire::text_hits(&body)
    }

    /// Up to `steps` songs from `from` towards `to`; `to` is the last one and
    /// `from` is not in it. AudioMuse-AI's `find_path` names them; an instance
    /// without that call gets klang's own walk. `Error::NoPath`: there is none.
    pub fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<String>, Error> {
        let each = self.limit.unwrap_or(Duration::MAX);
        self.path_while(from, to, steps, &|| Some(each))
    }

    /// `path` whose requests share one budget: before each, `left` gives the time it may
    /// take; none ends the way with `Error::TimedOut`.
    pub fn path_while(
        &self,
        from: &str,
        to: &str,
        steps: usize,
        left: &dyn Fn() -> Option<Duration>,
    ) -> Result<Vec<String>, Error> {
        if steps == 0 {
            return Ok(Vec::new());
        }
        if from == to {
            return Ok(vec![to.to_string()]);
        }

        match self.during(left)?.found_path(from, to, steps) {
            Err(Error::NotOffered) => self.walked_path(from, to, steps, left),
            answer => answer,
        }
    }

    /// The client for the next request of a way.
    fn during(&self, left: &dyn Fn() -> Option<Duration>) -> Result<Client, Error> {
        Ok(self.within(left().ok_or(Error::TimedOut)?))
    }

    /// The server's way; it counts both ends, and may give fewer songs than asked.
    fn found_path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<String>, Error> {
        let query = vec![
            pair("start_song_id", from),
            pair("end_song_id", to),
            pair("max_steps", &(steps + 1).to_string()),
        ];
        let body = self.get(FIND_PATH, query, SEARCH_TIMEOUT)?;
        let found = wire::found_path(&body)?;
        if found.is_empty() {
            return Err(Error::NoPath);
        }

        // The first and last are the ends, perhaps under the id of a copy (album, best-of):
        // the asked ones stand for them.
        let between = found.get(1..found.len() - 1).unwrap_or_default();
        let mut seen: HashSet<&str> = HashSet::from([from, to]);
        let mut path: Vec<String> = between
            .iter()
            .filter(|id| seen.insert(id.as_str()))
            .take(steps - 1)
            .cloned()
            .collect();
        path.push(to.to_string());

        Ok(path)
    }

    /// The walk for an instance without `find_path`. It is greedy. The songs
    /// around `to` give each song's distance to it:
    /// ```text
    ///  from ─▶ a ─▶ b ─▶ to      each hop: among the neighbours of the song
    ///  d=.9   .6   .3    0       we are at, the one nearest to the waypoint
    ///                            distance that is closer to `to` than we are
    /// ```
    /// It ends early, at `to`, when no neighbour is closer.
    fn walked_path(
        &self,
        from: &str,
        to: &str,
        steps: usize,
        left: &dyn Fn() -> Option<Duration>,
    ) -> Result<Vec<String>, Error> {
        let pool = self.during(left)?.similar(to, PATH_POOL)?;
        if pool.is_empty() {
            return Err(Error::NoPath);
        }
        let target: HashMap<&str, f32> = pool
            .iter()
            .map(|hit| (hit.id.as_str(), hit.distance))
            .collect();
        // A start outside the pool is at least as far as the pool's farthest song.
        let farthest = pool.iter().map(|hit| hit.distance).fold(0., f32::max);
        let start_distance = target.get(from).copied().unwrap_or(farthest);

        let mut visited: HashSet<String> = HashSet::from([from.to_string(), to.to_string()]);
        let mut path = Vec::new();
        let mut here = from.to_string();
        let mut here_distance = start_distance;

        for hop in 1..steps {
            let near = self.during(left)?.similar(&here, PATH_NEIGHBOURS)?;
            // Only the start can be a song the server does not know.
            if hop == 1 && near.is_empty() {
                return Err(Error::NoPath);
            }
            if near.iter().any(|hit| hit.id == to) {
                break;
            }

            let waypoint = start_distance * (steps - hop) as f32 / steps as f32;
            let next = near
                .iter()
                .filter(|hit| !visited.contains(&hit.id))
                .filter_map(|hit| Some((&hit.id, *target.get(hit.id.as_str())?)))
                .filter(|(_, distance)| *distance < here_distance)
                .min_by(|a, b| (a.1 - waypoint).abs().total_cmp(&(b.1 - waypoint).abs()));
            let Some((id, distance)) = next else {
                break;
            };

            visited.insert(id.clone());
            path.push(id.clone());
            here = id.clone();
            here_distance = distance;
        }
        path.push(to.to_string());

        Ok(path)
    }

    /// What it heard in each of `ids`, in that order; a song it has not
    /// analysed is left out.
    pub fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        let mut found = Vec::new();
        for id in ids {
            let query = vec![pair("id", id)];
            let body = match self.get("/external/get_score", query, QUICK_TIMEOUT) {
                Err(Error::Status(NOT_FOUND)) => continue,
                answer => answer?,
            };

            found.push(wire::score(id, &body)?);
        }

        Ok(found)
    }

    /// Fade points for the pair, then the transition between them. Blocks for
    /// up to two minutes: the server analyses both songs.
    pub fn transition(&self, from: &str, to: &str) -> Result<ServerPlan, Error> {
        let body = serde_json::json!({ "item_ids": [from, to], "keep_order": true }).to_string();
        let fades = self.send(
            Method::Post,
            "/api/recording_search/smart_fade",
            Vec::new(),
            Some(body),
            FADE_TIMEOUT,
        )?;
        let (out, enter) = wire::fade_points(&fades, from, to)?;

        let query = vec![
            pair("from_id", from),
            pair("to_id", to),
            pair("out", &out.to_string()),
            pair("in", &enter.to_string()),
        ];
        let plan = match self.get(
            "/api/recording_search/transition",
            query,
            TRANSITION_TIMEOUT,
        ) {
            Err(Error::Status(BAD_REQUEST)) => return Err(Error::NoRoom),
            answer => answer?,
        };

        wire::plan(&plan)
    }

    fn get(&self, path: &str, query: Query, timeout: Duration) -> Result<Vec<u8>, Error> {
        self.send(Method::Get, path, query, None, timeout)
    }

    /// Sends the request and returns the body of a successful answer.
    fn send(
        &self,
        method: Method,
        path: &str,
        query: Query,
        body: Option<String>,
        timeout: Duration,
    ) -> Result<Vec<u8>, Error> {
        let request = Request {
            method,
            url: format!("{}{path}", self.inner.base),
            query,
            body,
            bearer: self.inner.token.clone(),
            timeout: self.limit.map_or(timeout, |limit| limit.min(timeout)),
        };
        let Reply { status, body } = self.inner.transport.send(&request)?;

        match status {
            UNAUTHORIZED | FORBIDDEN => Err(Error::Rejected),
            HTTP_OK_FIRST..=HTTP_OK_LAST => Ok(body),
            BAD_REQUEST if path == FIND_PATH && wire::error_says(&body, SAME_SONG) => {
                Err(Error::SameSong)
            }
            // The call's own 404 carries a JSON error; an instance without it sends a page.
            NOT_FOUND if path == FIND_PATH && wire::is_error(&body) => Err(Error::NoPath),
            NOT_FOUND if path == FIND_PATH => Err(Error::NotOffered),
            // 404 and 503 on the transition endpoints: not offered.
            NOT_FOUND | UNAVAILABLE if path.contains("recording_search") => Err(Error::NotOffered),
            status => Err(Error::Status(status)),
        }
    }
}
