//! Rooms and halls.

use super::super::events::{Pitch, Sound};
use super::super::synth::{Color, drone_layer, low, noise_layer};
use super::{BELL, SINE, Scene, WARM, burst, events, scene_of, tone};
use crate::settings::FilterKind::{HighPass, LowPass};

const PENCIL: Sound = Sound::Scratch {
    hz: (2500.0, 3800.0),
    strokes: 6.0,
};
const BRUSH: Sound = Sound::Scratch {
    hz: (1000.0, 2200.0),
    strokes: 1.6,
};

pub const SATZ: Scene = scene_of(
    0.4,
    &[
        low(Color::Brown, 300.0, 0.35),
        events(PENCIL, 7, (0.15, 1.8), 1.0).place(-0.2, 0.15),
        events(burst(1800.0, 1900.0, 7.0), 28, (0.003, 0.04), 1.1)
            .steady(0.0, 0.0)
            .place(0.6, 0.0),
        events(burst(1250.0, 1300.0, 7.0), 28, (0.003, 0.04), 0.8)
            .steady(0.5, 0.0)
            .place(0.6, 0.0),
    ],
);

pub const LAUSCHEN: Scene = scene_of(
    3.5,
    &[
        low(Color::Brown, 200.0, 0.3),
        events(tone(Pitch::Scale(5, 9), 1.0, WARM), 5, (1.8, 3.0), 0.8)
            .place(-0.8, 0.1)
            .send(1.0),
        events(tone(Pitch::Scale(9, 13), 1.0, SINE), 5, (1.5, 3.0), 0.6)
            .place(0.8, 0.1)
            .send(1.0),
        events(Sound::Voice { hz: (180.0, 260.0) }, 4, (1.0, 2.0), 0.5)
            .place(0.2, 0.7)
            .send(1.0),
    ],
);

pub const TREPPENHAUS: Scene = scene_of(
    4.0,
    &[
        low(Color::Brown, 350.0, 0.4),
        events(burst(400.0, 700.0, 2.0), 22, (0.006, 0.09), 2.0)
            .steady(0.0, 0.08)
            .place(-0.3, 0.3)
            .send(1.0),
        events(tone(Pitch::Hz(65.0, 80.0), 0.7, SINE), 2, (0.02, 0.5), 2.5)
            .place(0.7, 0.1)
            .send(1.0),
    ],
);

pub const FLUR: Scene = scene_of(
    2.8,
    &[
        low(Color::Pink, 500.0, 0.5).swell(2, 0.4),
        events(burst(280.0, 420.0, 2.0), 36, (0.012, 0.1), 1.2)
            .steady(0.0, 0.06)
            .place(0.0, 0.5)
            .send(0.8),
        events(burst(1050.0, 1100.0, 9.0), 20, (0.003, 0.08), 1.0)
            .steady(0.25, 0.0)
            .place(-0.6, 0.0)
            .send(0.7),
        events(burst(780.0, 820.0, 9.0), 20, (0.003, 0.08), 0.8)
            .steady(0.75, 0.0)
            .place(-0.6, 0.0)
            .send(0.7),
    ],
);

pub const TUSCHE: Scene = scene_of(
    1.4,
    &[
        low(Color::Brown, 500.0, 0.3),
        events(BRUSH, 8, (0.4, 1.6), 1.1).place(0.0, 0.5),
        events(tone(Pitch::Scale(11, 16), 1.6, SINE), 7, (0.004, 0.14), 1.6).send(0.9),
    ],
);

pub const DIRIGENT: Scene = scene_of(
    2.4,
    &[
        low(Color::Pink, 600.0, 0.4).swell(5, 0.3),
        events(Sound::Voice { hz: (110.0, 240.0) }, 26, (0.5, 2.0), 0.35).send(0.8),
        events(tone(Pitch::Scale(9, 9), 1.004, WARM), 5, (1.2, 2.5), 1.3).send(0.8),
        events(tone(Pitch::Scale(4, 4), 0.997, WARM), 4, (1.5, 3.0), 1.4).send(0.8),
    ],
);

pub const OUIJA: Scene = scene_of(
    3.0,
    &[
        noise_layer(Color::Pink, LowPass, 600.0, 5.0, 0.6)
            .swell(3, 0.7)
            .sweep(0.7),
        drone_layer(65.4, &[1.0, 1.06, 1.5], 1, 0.7).swell(2, 0.5),
        events(
            Sound::Creak {
                hz: (500.0, 1000.0),
            },
            6,
            (0.15, 1.2),
            1.3,
        )
        .send(0.7),
    ],
);

pub const BILDHOEREN: Scene = scene_of(
    3.2,
    &[
        low(Color::Pink, 1000.0, 0.45).swell(2, 0.2),
        noise_layer(Color::White, HighPass, 2000.0, 0.7, 0.03),
        events(burst(600.0, 900.0, 2.0), 14, (0.01, 0.08), 2.4)
            .steady(0.0, 0.15)
            .place(0.4, 0.3)
            .send(1.0),
        events(Sound::Voice { hz: (130.0, 220.0) }, 3, (0.6, 1.8), 0.8).send(1.0),
    ],
);

pub const LINIE: Scene = scene_of(
    4.0,
    &[
        low(Color::Brown, 260.0, 0.9).swell(1, 0.8),
        low(Color::Pink, 900.0, 0.3).swell(1, 0.95),
        events(burst(700.0, 900.0, 3.0), 24, (0.005, 0.07), 0.9)
            .steady(0.0, 0.0)
            .place(-0.4, 0.2)
            .send(0.8),
        events(burst(650.0, 850.0, 3.0), 24, (0.005, 0.07), 0.7)
            .steady(0.17, 0.0)
            .place(-0.3, 0.2)
            .send(0.8),
        events(tone(Pitch::Scale(10, 10), 1.0, BELL), 1, (0.05, 1.5), 0.7)
            .place(0.6, 0.0)
            .send(1.0),
    ],
);

pub const BLOCK: Scene = scene_of(
    1.8,
    &[
        low(Color::Brown, 500.0, 0.6),
        noise_layer(Color::Pink, LowPass, 330.0, 8.0, 0.4)
            .swell(2, 1.0)
            .sweep(0.2),
        events(Sound::Voice { hz: (140.0, 280.0) }, 7, (0.3, 1.8), 0.8)
            .place(-0.4, 0.5)
            .send(0.8),
        events(tone(Pitch::Scale(5, 6), 0.84, WARM), 9, (0.08, 0.4), 0.9)
            .place(0.6, 0.2)
            .send(0.7),
        events(burst(1500.0, 2500.0, 2.0), 8, (0.005, 0.06), 0.5).send(1.0),
    ],
);

pub const THEKE: Scene = scene_of(
    0.9,
    &[
        low(Color::Pink, 450.0, 0.5).swell(4, 0.3),
        drone_layer(98.0, &[1.0, 2.0, 3.0], 0, 0.25),
        events(Sound::Voice { hz: (95.0, 230.0) }, 30, (0.2, 1.6), 0.5).send(0.5),
        events(
            tone(Pitch::Scale(18, 22), 1.0, BELL),
            11,
            (0.003, 0.35),
            0.9,
        )
        .send(0.6),
    ],
);
