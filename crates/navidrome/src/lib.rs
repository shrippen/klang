//! Navidrome client: the Subsonic / OpenSubsonic API with token authentication.
//!
//! ```text
//!  Client ──▶ wire (JSON ⇄ types) ──▶ http::Transport ──▶ klang-http
//!     └─▶ auth (token, salt)
//! ```
//! Blocking; the player calls it from background threads.

mod auth;
mod client;
mod error;
mod html;
mod http;
mod model;
mod wire;

#[cfg(test)]
mod tests;

pub use client::{Client, Config};
pub use error::Error;
pub use model::{
    Album, AlbumOrder, Also, Artist, ArtistInfo, Codec, Contributor, Delivery, DiscTitle, Genre,
    Hits, Line, Lyrics, Mark, Markable, Movement, Person, PlayQueue, Playlist, Release, ReplayGain,
    Scrobble, Song, Translation, Word,
};
