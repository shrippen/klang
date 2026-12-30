//! Radio Browser (<https://www.radio-browser.info>), the public list of internet radios:
//! fetched whole, put into places, searched. Nothing is told back to it (no clicks, no
//! votes), and nothing here asks by itself: the caller does, and keeps what came.
//!
//! ```text
//!  Client::fetch ──▶ Vec<Record> ──▶ Directory::arrange ──▶ places (towns, countries, states)
//!   (one long GET)    (kept by       └ same station once        └ their stations, busiest first
//!                      the caller)   └ search(words)
//! ```
//! Blocking; the player calls it from background threads.

mod arrange;
mod client;
mod directory;
mod error;
mod fold;
mod gazetteer;
mod locate;
mod merge;
mod record;

#[cfg(test)]
mod tests;

pub use client::Client;
pub use directory::{Directory, Found, Kind, Place, Station, Wire};
pub use error::Error;
pub use fold::{searched, words};
pub use record::Record;
