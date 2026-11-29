//! buttplug.io devices through Intiface Central, following the music.
//!
//! Ported from the kopuz buttplug plugin. [`Haptik`] runs the connection on its
//! own thread, so the player never waits for the network.
//!
//! ```text
//!   player ---- feed / halt / set / scan ---> haptik.rs (thread, state behind a Mutex)
//!                                                 |
//!                                             engine.rs   follow.rs  prefs.rs
//!                                                 |
//!                                             session.rs
//!                                              |       |
//!                                      protocol.rs   ws.rs --- TCP ---> Intiface Central
//! ```

mod engine;
mod follow;
mod haptik;
mod prefs;
mod protocol;
mod session;
#[cfg(test)]
mod testkit;
mod ws;

pub use engine::{Scan, Status};
pub use follow::Follow;
pub use haptik::{Ability, BadAddress, Device, Haptik};
pub use prefs::{DEFAULT_MASTER, DevicePrefs, Prefs};
