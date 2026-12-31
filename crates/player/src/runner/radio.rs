//! The internet radio's effects: what receives it, its tape, the search for its title.

use super::Runner;
use crate::core::Effect;
use crate::on_air;

impl Runner {
    pub(super) fn station_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Tune {
                take,
                radio,
                origin,
                stream,
            } => {
                let wanted = on_air::Wanted {
                    library: &self.parts.library,
                    radio: &radio,
                    origin: &origin,
                    take,
                };
                let facts = self.facts.0.clone();
                let tuner = on_air::Reception::tune(&wanted, stream, &self.parts.cache, facts);
                self.tuner = Some(tuner);
            }
            Effect::Untune => self.tuner = None,
            Effect::Replay { stream, spot } => {
                if let Some(tuner) = &mut self.tuner {
                    tuner.replay(stream, spot);
                }
            }
            Effect::Hangup(gone) => {
                if let Some(tuner) = &mut self.tuner {
                    tuner.hangup(gone);
                }
            }
            Effect::Redial {
                take,
                radio,
                origin,
            } => {
                let wanted = on_air::Wanted {
                    library: &self.parts.library,
                    radio: &radio,
                    origin: &origin,
                    take,
                };
                if let Some(tuner) = &mut self.tuner {
                    tuner.redial(&wanted);
                }
            }
            Effect::Search { radio, title } => self.search(radio, title),
            _ => {}
        }
    }
}
