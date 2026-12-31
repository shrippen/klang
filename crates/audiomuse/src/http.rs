//! The way to the server, a trait over "send request, get status and body", so the rest is
//! tested without one. Limits and redirects: `klang-http`.

use std::fmt;
use std::time::Duration;

use klang_http::{Agent, Body, Call, Failure};

use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Get,
    Post,
}

#[derive(Clone, PartialEq)]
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

/// Without the token.
impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bearer = if self.bearer.is_empty() { "" } else { "***" };
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("query", &self.query)
            .field("body", &self.body)
            .field("bearer", &bearer)
            .field("timeout", &self.timeout)
            .finish()
    }
}

pub(crate) struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

pub(crate) trait Transport: Send + Sync {
    fn send(&self, request: &Request) -> Result<Reply, Error>;
}

impl Transport for Agent {
    fn send(&self, request: &Request) -> Result<Reply, Error> {
        let body = match request.method {
            Method::Get => Body::None,
            Method::Post => Body::Json(request.body.as_deref().unwrap_or_default()),
        };
        let mut reply = Agent::send(
            self,
            &Call {
                url: &request.url,
                query: &request.query,
                body,
                bearer: &request.bearer,
                header: None,
                timeout: Some(request.timeout),
            },
        )?;
        let status = reply.status().as_u16();
        let body = reply.body_mut().read_to_vec().map_err(Failure::from)?;

        Ok(Reply { status, body })
    }
}

#[cfg(test)]
mod tests;
