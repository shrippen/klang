//! `klangd`, klang's service as a program of its own. The window starts it from the folder of
//! its own program; `--demo` (builds with the feature `demo` only) plays the made-up library.

use std::io::ErrorKind;
use std::process::ExitCode;

use klang_wire::{BUSY_EXIT, World};

const DEMO_SWITCH: &str = "--demo";

fn main() -> ExitCode {
    klang_daemon::logging::start();

    // Without the feature it must not open the person's library in the demo's place.
    let demo_asked = std::env::args().any(|arg| arg == DEMO_SWITCH);
    if demo_asked && !cfg!(feature = "demo") {
        log::error!("this build has no demo library: {DEMO_SWITCH} needs the feature `demo`");
        return ExitCode::FAILURE;
    }

    let world = match demo_asked {
        true => World::Demo,
        false => World::Person,
    };
    match klang_daemon::listen(world) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            log::error!("{why}");
            match why.kind() {
                ErrorKind::ResourceBusy => ExitCode::from(BUSY_EXIT),
                _ => ExitCode::FAILURE,
            }
        }
    }
}
