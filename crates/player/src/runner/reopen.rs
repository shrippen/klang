//! What new output settings ask of the engine.

use klang_engine::Sharing;

use crate::core::Outlet;
use crate::settings::Output;

/// What to do with the output.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Change {
    None,
    /// Another wish: the chosen device is asked for, what was refused before forgotten.
    Wish,
    /// The same wish opened anew.
    Reopen,
}

/// Whether the card wanted alone is open or refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Card {
    Had,
    Refused,
}

/// The engine takes other rates only with the output opened anew, a short silence: worth
/// it where a card is had alone. One refused or given to another program is not asked for
/// again over this; the next opening passes the rates on.
pub(super) fn change(old: &Output, new: &Output, outlet: Outlet, card: Card) -> Change {
    let wish = |out: &Output| (out.device.clone(), out.asked());
    if wish(new) != wish(old) {
        return Change::Wish;
    }
    if new.layout != old.layout {
        return Change::Reopen;
    }
    let had = outlet == Outlet::Chosen && card == Card::Had && new.asked() == Sharing::Exclusive;
    match had && new.rates != old.rates {
        true => Change::Reopen,
        false => Change::None,
    }
}

#[cfg(test)]
mod tests {
    use klang_dsp::Layout;

    use super::*;
    use crate::settings::{OutputRates, OutputSharing};

    fn alone(rates: OutputRates) -> Output {
        Output {
            device: Some("alsa:front:CARD=USB,DEV=0".into()),
            sharing: OutputSharing::Exclusive,
            rates,
            ..Output::default()
        }
    }

    #[test]
    fn another_device_is_a_new_wish_another_layout_is_not() {
        let old = alone(OutputRates::Follow);
        let device = Output {
            device: None,
            ..old.clone()
        };
        assert_eq!(
            change(&old, &device, Outlet::Default, Card::Refused),
            Change::Wish
        );
        let new = Output {
            layout: Layout::Quad,
            ..old.clone()
        };
        assert_eq!(
            change(&old, &new, Outlet::Default, Card::Refused),
            Change::Reopen
        );
    }

    #[test]
    fn other_rates_reopen_only_a_card_had_alone() {
        let (old, new) = (alone(OutputRates::Follow), alone(OutputRates::Fixed));
        assert_eq!(
            change(&old, &new, Outlet::Chosen, Card::Had),
            Change::Reopen
        );
        assert_eq!(
            change(&new, &old, Outlet::Chosen, Card::Had),
            Change::Reopen
        );
        // Refused or given away: not asked for again over this.
        assert_eq!(
            change(&old, &new, Outlet::Chosen, Card::Refused),
            Change::None
        );
        assert_eq!(change(&old, &new, Outlet::Default, Card::Had), Change::None);
        assert_eq!(change(&old, &old, Outlet::Chosen, Card::Had), Change::None);

        let shared = |rates| Output {
            sharing: OutputSharing::Shared,
            ..alone(rates)
        };
        let (old, new) = (shared(OutputRates::Follow), shared(OutputRates::Fixed));
        assert_eq!(change(&old, &new, Outlet::Chosen, Card::Had), Change::None);
    }
}
