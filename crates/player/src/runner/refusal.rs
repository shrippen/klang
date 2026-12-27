//! Why the card wanted alone is not open so, kept for the settings to say.

use klang_engine::{Event as EngineEvent, Held, Loss, Opened, Sharing};

use super::reopen::Card;
use crate::NotAlone;

#[derive(Default)]
pub(super) struct Refusal {
    why: Option<NotAlone>,
    /// Whether the card was seen not open alone since the reason came. An event comes before
    /// the status changes: until then the status still shows the output that was lost.
    left: bool,
    /// The last look showed the chosen card open alone, and it was not given up.
    alone: bool,
}

impl Refusal {
    /// What the engine told, while the card is `wanted` alone or not.
    pub(super) fn note(&mut self, event: &EngineEvent, wanted: Sharing) {
        // The card open alone was pulled out: what was said of it is over. Losing what
        // stands in for it says nothing of the card.
        let gone = matches!(
            event,
            EngineEvent::DeviceLost {
                cause: Loss::Gone,
                ..
            }
        );
        if gone && self.alone {
            self.forget();
            return;
        }
        let why = match event {
            EngineEvent::OutputFailed { denied, .. } => {
                denied.map_or(NotAlone::Failed, NotAlone::Denied)
            }
            EngineEvent::DeviceLost {
                cause: Loss::TakenBack,
                ..
            } => NotAlone::Taken,
            _ => return,
        };
        if wanted == Sharing::Exclusive {
            self.why = Some(why);
            self.left = false;
        }
    }

    /// The reason to tell with `open` playing: none once the card is open alone, or where it
    /// is not `wanted` so.
    pub(super) fn now(&mut self, open: Option<&Opened>, wanted: Sharing) -> Option<NotAlone> {
        let alone = open.is_some_and(|o| o.sharing == Sharing::Exclusive && o.held == Held::Asked);
        self.left |= !alone;
        if (alone && self.left) || wanted == Sharing::Shared {
            self.why = None;
        }
        // Given up, the card may be seen open once more: it is the one already lost.
        self.alone = alone && self.why != Some(NotAlone::Taken);
        self.why
    }

    /// Whether the card wanted alone is so, as far as was told.
    pub(super) fn card(&self) -> Card {
        match self.why {
            Some(_) => Card::Refused,
            None => Card::Had,
        }
    }

    /// Another wish: what was said of the old one does not hold.
    pub(super) fn forget(&mut self) {
        self.why = None;
    }
}

#[cfg(test)]
mod tests {
    use klang_engine::Format;

    use super::*;

    fn open(sharing: Sharing, held: Held) -> Opened {
        Opened {
            id: "alsa:usb".into(),
            held,
            sharing,
            rate: 48_000,
            format: Format::I32,
        }
    }

    /// The engine's event is there before its status changes.
    #[test]
    fn a_card_taken_back_stays_said_until_it_is_open_alone_again() {
        let alone = open(Sharing::Exclusive, Held::Asked);
        let default = open(Sharing::Shared, Held::Fallback);
        let mut refusal = Refusal::default();
        let now = |refusal: &mut Refusal, open| refusal.now(open, Sharing::Exclusive);
        assert_eq!(now(&mut refusal, Some(&alone)), None);

        let taken = EngineEvent::DeviceLost {
            why: "asked".into(),
            cause: Loss::TakenBack,
        };
        refusal.note(&taken, Sharing::Exclusive);
        // The status of before the loss.
        assert_eq!(now(&mut refusal, Some(&alone)), Some(NotAlone::Taken));
        assert_eq!(now(&mut refusal, None), Some(NotAlone::Taken));
        assert_eq!(now(&mut refusal, Some(&default)), Some(NotAlone::Taken));
        assert_eq!(now(&mut refusal, Some(&alone)), None);
    }

    /// Given up, and the default does not open: the status may show the card once more
    /// before that is told.
    #[test]
    fn a_loss_after_the_card_was_taken_keeps_the_reason() {
        let alone = open(Sharing::Exclusive, Held::Asked);
        let lost = |cause| EngineEvent::DeviceLost {
            why: "lost".into(),
            cause,
        };
        let mut refusal = Refusal::default();
        refusal.now(Some(&alone), Sharing::Exclusive);
        refusal.note(&lost(Loss::TakenBack), Sharing::Exclusive);
        refusal.now(Some(&alone), Sharing::Exclusive);
        refusal.note(&lost(Loss::Gone), Sharing::Exclusive);
        assert_eq!(refusal.now(None, Sharing::Exclusive), Some(NotAlone::Taken));
    }

    /// Asked for right after it opened: the first look comes after the loss.
    #[test]
    fn a_card_taken_back_before_the_first_look_is_said() {
        let mut refusal = Refusal::default();
        let taken = EngineEvent::DeviceLost {
            why: "asked".into(),
            cause: Loss::TakenBack,
        };
        refusal.note(&taken, Sharing::Exclusive);
        let alone = open(Sharing::Exclusive, Held::Asked);
        let now = refusal.now(Some(&alone), Sharing::Exclusive);
        assert_eq!(now, Some(NotAlone::Taken));
    }

    #[test]
    fn a_card_that_is_gone_gives_no_reason() {
        let mut refusal = Refusal::default();
        let gone = EngineEvent::DeviceLost {
            why: "gone".into(),
            cause: Loss::Gone,
        };
        refusal.note(&gone, Sharing::Exclusive);
        assert_eq!(refusal.now(None, Sharing::Exclusive), None);
    }

    /// After a reason from a failed open the card is never seen as it was: once another
    /// output was, the card open alone clears it.
    #[test]
    fn a_reason_goes_once_the_card_is_open_alone_again() {
        let alone = open(Sharing::Exclusive, Held::Asked);
        let failed = EngineEvent::OutputFailed {
            why: "busy".into(),
            denied: None,
        };
        let mut refusal = Refusal::default();
        refusal.note(&failed, Sharing::Exclusive);
        let default = open(Sharing::Shared, Held::Fallback);
        let now = |refusal: &mut Refusal, open| refusal.now(open, Sharing::Exclusive);
        assert_eq!(now(&mut refusal, Some(&default)), Some(NotAlone::Failed));
        assert_eq!(now(&mut refusal, Some(&alone)), None);
    }

    /// A card pulled out: what was said of it before is over.
    #[test]
    fn a_card_that_is_gone_takes_the_old_reason_with_it() {
        let mut refusal = Refusal::default();
        let failed = EngineEvent::OutputFailed {
            why: "busy".into(),
            denied: None,
        };
        refusal.note(&failed, Sharing::Exclusive);
        // The card is the output open as it is pulled.
        let alone = open(Sharing::Exclusive, Held::Asked);
        refusal.now(Some(&alone), Sharing::Exclusive);
        let gone = EngineEvent::DeviceLost {
            why: "gone".into(),
            cause: Loss::Gone,
        };
        refusal.note(&gone, Sharing::Exclusive);
        assert_eq!(refusal.now(None, Sharing::Exclusive), None);
    }

    /// The default device standing in for a card given up is pulled out: the card is
    /// still the other program's.
    #[test]
    fn losing_the_stand_in_keeps_the_reason() {
        let mut refusal = Refusal::default();
        let lost = |cause| EngineEvent::DeviceLost {
            why: "lost".into(),
            cause,
        };
        refusal.note(&lost(Loss::TakenBack), Sharing::Exclusive);
        let default = open(Sharing::Shared, Held::Fallback);
        refusal.now(Some(&default), Sharing::Exclusive);
        refusal.note(&lost(Loss::Gone), Sharing::Exclusive);
        assert_eq!(refusal.now(None, Sharing::Exclusive), Some(NotAlone::Taken));
    }
}
