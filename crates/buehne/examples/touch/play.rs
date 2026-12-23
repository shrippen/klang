//! Plays the script on the table, frame by frame, with a steady song.

use klang_buehne::gpu::Gpu;
use klang_buehne::pick::Ray;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

use super::table::{Cue, Table, hand, script, view};

pub const FRAME: f32 = 1.0 / 60.0;
/// Beats a second.
const BEATS: f32 = 1.8;

fn heard(time: f32) -> Heard {
    let low = (1.0 - (time * BEATS).fract()).powi(2);
    Heard {
        level: 0.4 + 0.4 * low,
        low,
        mid: 0.5,
        high: (1.0 - (time * BEATS * 2.0).fract()).powi(3),
        beats: (time * BEATS) as i32,
        bands: [0.4; BANDS],
        running: true,
    }
}

pub struct Play {
    pub table: Table,
    ear: Ear,
    pub cues: Vec<Cue>,
    frame: u32,
}

impl Play {
    pub fn new() -> Self {
        Self {
            table: Table::new(),
            ear: Ear::default(),
            cues: script(),
            frame: 0,
        }
    }

    pub fn time(&self) -> f32 {
        self.frame as f32 * FRAME
    }

    /// Frame by frame up to `time`; says how the table stands then.
    pub fn until(&mut self, time: f32) -> Setting {
        let view = view(16.0 / 9.0);
        loop {
            self.frame += 1;
            self.ear.hear(&heard(self.time()), FRAME);
            let (aim, button) = hand(&self.cues, self.time());
            self.table.point(Ray::new(view.at, aim - view.at), button);
            let setting = self.table.step(FRAME, &self.ear.sound);
            if self.time() >= time - FRAME * 0.5 {
                return setting;
            }
        }
    }

    /// The picture of this moment.
    pub fn picture(
        &self,
        gpu: &Gpu,
        stage: &mut Stage,
        setting: &Setting,
        size: [u32; 2],
    ) -> Vec<u8> {
        let now = Now {
            props: self.table.props(),
            setting,
            sound: &self.ear.sound,
            time: self.time(),
        };
        let view = view(size[0] as f32 / size[1] as f32);
        still(gpu, stage, &[view], size, &now)
            .expect("a picture")
            .remove(0)
    }

    pub fn stage(&self, gpu: &Gpu, quality: Quality) -> Stage {
        let mut stage = Stage::new(gpu, &self.table, quality).unwrap_or_else(|why| panic!("{why}"));
        Table::pictures(&mut stage);
        stage
    }
}
