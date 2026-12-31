//! What is heard of the engine's `playing` source, for the status: the station, and the way
//! of the sound, gathered where engine, settings and core are at hand.

use klang_engine::{Opened, Status};
use klang_navidrome::{Delivery, Song};

use super::Runner;
use crate::core::{Heard, OnAir};
use crate::path::{Facts, Origin, SoundPath, sound_path};

impl Runner {
    /// The station tuned to, told whether its stream is heard.
    pub(super) fn on_air(&self, playing: Option<&str>, waiting: bool) -> Option<OnAir> {
        let sounds = self.core.air_source() == playing && !waiting;
        let heard = match sounds {
            true => Heard::Sound,
            false => Heard::Nothing,
        };
        self.core.on_air(heard)
    }

    /// The way of what `engine` plays into `output`; none while nothing is decoded.
    pub(super) fn sound_path(
        &self,
        engine: &Status,
        output: Option<&Opened>,
        song: Option<&Song>,
        on_air: bool,
    ) -> Option<SoundPath> {
        let origin = match (self.core.in_scene(), on_air) {
            (true, _) => Origin::Mode,
            (false, true) => Origin::Radio,
            (false, false) => Origin::Song,
        };
        let library = &self.parts.library;
        let delivery = song
            .filter(|_| origin == Origin::Song)
            .map_or(Delivery::Original, |song| library.delivered(&song.id));

        Some(sound_path(&Facts {
            origin,
            signal: engine.signal?,
            song,
            delivery,
            dsp: &self.applied.dsp,
            volume: self.applied.output.volume,
            hush: self.hush,
            layout: engine.layout,
            output: output?,
        }))
    }
}
