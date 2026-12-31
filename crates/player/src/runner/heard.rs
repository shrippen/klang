//! What is heard of the engine's `playing` source, for the status: the station, and the way
//! of the sound, gathered where engine, settings and core are at hand.

use klang_engine::{Opened, Status};
use klang_navidrome::{Delivery, Song};

use super::Runner;
use crate::core::{Heard, Input, OnAir};
use crate::path::{Facts, Origin, SoundPath, sound_path};

impl Runner {
    /// How long the song playing turned out to be, and where it is.
    pub(super) fn heard_at(&mut self, engine: &klang_engine::Status) {
        let Some(id) = engine.playing.clone() else {
            return;
        };
        if let Some(length_s) = engine.length_s {
            let id = id.clone();
            self.step(Input::Measured { id, length_s });
        }
        // The core plans past what is rendered, not what is heard.
        self.step(Input::Ahead(engine.rendered_s - engine.position_s));
        self.step(Input::Position {
            id,
            seconds: engine.position_s,
        });
    }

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
