//! What klang's window and its service say to each other: one JSON message per line, one
//! ordered stream each way. No player, no Qt.
//!
//! ```text
//!   window ── ToService: Do(command) | Ask{id, query} ──▶ service
//!   window ◀── ToWindow: Welcome | Taken | Reply{id, reply} | Update ─────  service
//! ```

mod frame;
mod message;
mod outbox;
mod place;
mod word;

pub use frame::{FrameError, Lines, send};
pub use message::{
    Change, Command, Found, Json, Levels, Live, Load, Page, Play, Property, Query, Reply, Shelves,
    ToService, ToWindow, Transport, Update, Write,
};
pub use outbox::Outbox;
pub use place::{BUSY_EXIT, World, socket};
pub use word::{After, Kind, Mark, Outcome, Repeat, SleepKind, Spot, What, Window};

/// The setting path of the Navidrome password.
pub const PASSWORD: &str = "navidrome.password";
/// The setting path of the AudioMuse-AI token.
pub const TOKEN: &str = "audiomuse.token";
/// The settings that lie in the key store, not in the file.
pub const SECRETS: [&str; 2] = [PASSWORD, TOKEN];

#[cfg(test)]
mod tests;
