//! OPRA (<https://github.com/opra-project/OPRA>), the open collection of headphone equalizer
//! profiles, data CC BY-SA 4.0: one file, fetched whole and read into headphones with their
//! profiles. Nothing is told back, and nothing here asks by itself: the caller does, keeps
//! what came and searches it.
//!
//! ```text
//!  Client::fetch ──▶ JSON lines: vendor │ product │ eq ──parse──▶ Vec<Headphone>
//!   (one GET)          12 MB, 1.2 MB packed                       └ profiles, as klang's EQ takes them
//! ```
//! Blocking; the player calls it from background threads.

mod client;
mod parse;

#[cfg(test)]
mod tests;

pub use client::{Client, Error};
pub use parse::{Headphone, Profile, parse};
