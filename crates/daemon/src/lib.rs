//! klang's service: the core with the player, MPRIS and notifications. A window talks to it
//! over the wire; it knows nothing of Qt. The program is `klangd` (`main.rs`, `listen.rs`).

mod core;
mod ledger;
mod listen;
mod mpris;
mod notify;
mod service;
mod views;

use std::io;

/// The log of a program that runs the service.
pub use klang_player::logging;
pub use listen::listen;
pub use service::Service;

#[cfg(feature = "testing")]
pub use crate::core::Scratch;

/// Starts the service on a thread of its own, with the person's settings and library.
pub fn serve() -> io::Result<Service> {
    service::serve(core::Core::new)
}

/// As `serve`, for a test of a window: its files in `dir`, into the silent device, secrets
/// in memory, on no bus.
#[cfg(feature = "testing")]
pub fn serve_scratch(dir: &std::path::Path, library: Scratch) -> io::Result<Service> {
    let dir = dir.to_path_buf();
    service::serve(move || core::Core::scratch(&dir, library))
}
