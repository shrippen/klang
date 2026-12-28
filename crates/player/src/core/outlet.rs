//! Which output is asked for, and how the one open is told.

use klang_engine::{Held, Opened, Sharing};

/// Where the music goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Outlet {
    /// The device the settings name; the engine takes the default where that is missing.
    Chosen,
    Default,
}

impl Outlet {
    /// The device and the sharing to ask the engine for.
    pub(crate) fn wants(self, output: &crate::settings::Output) -> (Option<String>, Sharing) {
        let device = match self {
            Outlet::Chosen => output.device.clone(),
            Outlet::Default => None,
        };
        let sharing = match self {
            Outlet::Chosen => output.asked(),
            Outlet::Default => Sharing::Shared,
        };
        (device, sharing)
    }
}

/// The engine's output as the person chose: after a loss the default is asked for, which
/// the engine takes for the wish itself.
pub(crate) fn heard_on(open: Opened, chosen: Option<&str>, outlet: Outlet) -> Opened {
    if outlet == Outlet::Chosen {
        return open;
    }
    let held = match chosen {
        Some(chosen) if chosen != open.id => Held::Fallback,
        _ => open.held,
    };
    Opened { held, ..open }
}
