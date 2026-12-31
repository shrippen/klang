//! The way to the server, a trait over "send request, get status and body", so the rest is
//! tested without one. Limits and redirects: `klang-http`.

use std::io::Read;
use std::time::Duration;

use klang_http::{Agent, Body, Call};

use crate::error::Undelivered;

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
    fn send(&self, request: &Request) -> Result<Reply, Undelivered>;
}

impl Transport for Agent {
    fn send(&self, request: &Request) -> Result<Reply, Undelivered> {
        let reply = Agent::deliver(
            self,
            &Call {
                url: &request.url,
                query: &[],
                body: Body::Form(&request.form),
                bearer: "",
                header: None,
                timeout: request.timeout,
            },
        )
        .map_err(|(failure, arrival)| Undelivered {
            error: failure.into(),
            arrival,
        })?;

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
