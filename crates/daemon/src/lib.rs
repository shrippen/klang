//! klang's service: the core with the player, MPRIS, notifications and the symbol in the
//! panel. A window talks to it
//! over the wire; it knows nothing of Qt. The program is `klangd` (`main.rs`, `listen.rs`,
//! `host.rs`).

mod awake;
mod core;
#[cfg(feature = "demo")]
mod demo_speaker;
mod host;
mod icons;
mod lang;
mod ledger;
mod listen;
mod mpris;
mod note;
mod notify;
mod panel;
mod program;
mod service;
mod views;

use std::io;

/// The package's .desktop file: by it the desktop knows klang's name and symbol.
const DESKTOP_ENTRY: &str = "org.shrippen.klang";

/// The log of a program that runs the service.
pub use klang_player::logging;
pub use listen::listen;
pub use service::Service;

#[cfg(feature = "testing")]
pub use crate::core::Scratch;

/// Starts the service on a thread of its own, with the person's settings and library, and
/// the note of the klangd it replaces.
fn serve(
    note: Option<note::Note>,
    tell: impl Fn(service::Notice) + Send + 'static,
) -> io::Result<Service> {
    let open = move || {
        let mut core = core::Core::new();
        core.take_note(note);
        core
    };
    service::serve(open, tell)
}

/// As `serve`, for a test of a window: its files in `dir`, into the silent device, secrets
/// in memory, on no bus.
#[cfg(feature = "testing")]
pub fn serve_scratch(dir: &std::path::Path, library: Scratch) -> io::Result<Service> {
    let dir = dir.to_path_buf();
    service::serve(move || core::Core::scratch(&dir, library), |_| {})
}
