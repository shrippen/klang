//! Navidrome client: the Subsonic / OpenSubsonic API with token authentication.
//!
//! ```text
//!  Client ──▶ wire (JSON ⇄ types) ──▶ http::Transport ──▶ klang-http
//!     └─▶ auth (token, salt)
//!  Client ──▶ native (Navidrome's own API: sign-in, smart playlists) ──▶ klang-http
//!              └─▶ rules (Rules ⇄ Navidrome's JSON)
//! ```
//! Blocking; the player calls it from background threads.

mod auth;
mod client;
mod error;
mod html;
mod http;
mod model;
mod rules;
mod wire;

#[cfg(test)]
mod tests;

pub use client::{Client, Config, Consent, Scrobbled, SignInFor, SmartList};
pub use error::{Error, Undelivered};
pub use klang_http::Arrival;
pub use model::{
    Album, AlbumOrder, Also, Artist, ArtistInfo, Codec, Contributor, Delivery, DiscTitle, Genre,
    Hits, InternetRadio, Line, Lyrics, Mark, Markable, Movement, Person, PlayQueue, PlayState,
    Playback, Playlist, Release, ReplayGain, Scrobble, Song, Translation, Word,
};
pub use rules::{Condition, Field, Match, Op, Order, Rules, Sort, Value};
