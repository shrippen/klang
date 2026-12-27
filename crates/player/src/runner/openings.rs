//! Tells an output opened after a loss from the one lost.

use klang_engine::Status;

#[derive(Default)]
pub(super) struct Openings {
    /// Openings already told, or lost.
    counted: u64,
}

impl Openings {
    /// The output is gone; `status` may still show it.
    pub(super) fn lost(&mut self, status: &Status) {
        self.counted = status.openings;
    }

    /// Whether `status` shows an output not yet told of.
    pub(super) fn new_in(&mut self, status: &Status) -> bool {
        if status.output.is_none() || status.openings <= self.counted {
            return false;
        }
        self.counted = status.openings;
        true
    }
}

#[cfg(test)]
mod tests {
    use klang_engine::{Format, Held, Opened, Sharing};

    use super::*;

    fn status(openings: u64, open: bool) -> Status {
        let output = open.then(|| Opened {
            id: "alsa:usb".into(),
            held: Held::Asked,
            sharing: Sharing::Exclusive,
            rate: 48_000,
            format: Format::I32,
        });
        Status {
            openings,
            output,
            ..Status::default()
        }
    }

    /// The engine's event is there before its status changes: the lost one is not new.
    #[test]
    fn only_an_output_opened_after_the_loss_is_new() {
        let mut openings = Openings::default();
        assert!(openings.new_in(&status(1, true)));
        assert!(!openings.new_in(&status(1, true)));

        // Opened and lost before the first look at it.
        openings.lost(&status(2, true));
        assert!(!openings.new_in(&status(2, true)));
        assert!(!openings.new_in(&status(2, false)));
        assert!(openings.new_in(&status(3, true)), "the same device again");
    }
}
