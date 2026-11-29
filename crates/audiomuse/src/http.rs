//! The only place that talks HTTP. A trait over "send request, get status
//! and body", so the rest is tested without a server.

use std::time::Duration;

use crate::error::Error;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Request {
    pub method: Method,
    /// Without query.
    pub url: String,
    pub query: Vec<(String, String)>,
    /// A JSON document.
    pub body: Option<String>,
    /// Sent as a bearer token; empty sends none.
    pub bearer: String,
    pub timeout: Duration,
}

pub(crate) struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

pub(crate) trait Transport: Send + Sync {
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
    fn send(&self, request: &Request) -> Result<Reply, Error> {
        let query = request.query.iter().map(|(key, value)| (key, value));
        let bearer = format!("Bearer {}", request.bearer);
        let limit = Some(request.timeout);
        let answer = match request.method {
            Method::Get => {
                let mut call = self
                    .agent
                    .get(&request.url)
                    .config()
                    .timeout_global(limit)
                    .build();
                if !request.bearer.is_empty() {
                    call = call.header("Authorization", &bearer);
                }
                call.query_pairs(query).call()
            }
            Method::Post => {
                let mut call = self
                    .agent
                    .post(&request.url)
                    .config()
                    .timeout_global(limit)
                    .build();
                if !request.bearer.is_empty() {
                    call = call.header("Authorization", &bearer);
                }
                let body = request.body.clone().unwrap_or_default();
                call.query_pairs(query)
                    .content_type("application/json")
                    .send(body)
            }
        };
        let mut reply = answer.map_err(failure)?;
        let status = reply.status().as_u16();
        let body = reply.body_mut().read_to_vec().map_err(failure)?;

        Ok(Reply { status, body })
    }
}
