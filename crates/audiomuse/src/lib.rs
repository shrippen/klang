//! AudioMuse-AI client: similar songs, song paths, text search, scores, transitions.
//!
//! ```text
//!  Client ──▶ wire (JSON ⇄ types) ──▶ http::Transport ──▶ klang-http
//! ```
//! Blocking; the player calls it from background threads. Song ids are the
//! media server's (Navidrome's) song ids.

mod client;
mod error;
mod http;
mod wire;

#[cfg(test)]
mod tests;

pub use client::Client;
pub use error::Error;
pub use wire::{FadeStyle, Neighbour, Score, ServerPlan};
