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
    BySound, Change, Collection, Command, Endless, Found, HeadWish, Json, Levels, Lists, Live,
    Load, Local, Page, Past, Play, Property, Query, Reply, Shelves, ToService, ToWindow, Transport,
    Update, Wave, WayEnd, WorkedOut, Write,
};
pub use outbox::Outbox;
pub use place::{BUSY_EXIT, World, socket};
pub use word::{
    After, Counts, Feed, FullScreen, Guests, Kind, Mark, Outcome, Repeat, Show, SleepKind, Spot,
    WayBy, What, Window,
};

/// The version of what window and service say to each other; `Welcome` carries it. It goes
/// up when a message changes so that a side of the version before would misread or reject it:
/// a new variant is rejected; an added field that is read over there and has a default here
/// is not.
pub const PROTOCOL: u32 = 2;

/// The setting path of the Navidrome password.
pub const PASSWORD: &str = "navidrome.password";
/// The setting path of the AudioMuse-AI token.
pub const TOKEN: &str = "audiomuse.token";
/// The settings that say how klang signs in. Setting one may write to the key store: a new
/// address stores the secret for it.
pub const SIGN_INS: [&str; 5] = [
    "navidrome.url",
    "navidrome.user",
    PASSWORD,
    "audiomuse.url",
    TOKEN,
];

/// Where Wayland's activation token is handed on: with it a window may come to the front.
pub const TOKEN_VAR: &str = "XDG_ACTIVATION_TOKEN";
/// Bytes; a longer one is no token.
const TOKEN_MAX: usize = 1024;

/// `token` if the environment can take it, which a NUL in it would not allow. It is no
/// secret, yet not to be logged.
pub fn usable_token(token: Option<String>) -> Option<String> {
    token.filter(|token| !token.is_empty() && token.len() <= TOKEN_MAX && !token.contains('\0'))
}

#[cfg(test)]
mod tests;
