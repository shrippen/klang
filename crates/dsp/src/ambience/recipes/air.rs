//! Open air, water and earth.

use super::super::events::{Pitch, Sound};
use super::super::synth::{Color, drone_layer, low, noise_layer};
use super::{BELL, SINE, Scene, burst, events, scene_of, tone};
use crate::settings::FilterKind::{HighPass, LowPass};

pub const WETTER: Scene = scene_of(
    2.0,
    &[
        noise_layer(Color::Pink, LowPass, 2600.0, 0.7, 0.8).swell(3, 0.3),
        noise_layer(Color::Pink, LowPass, 500.0, 2.0, 0.9)
            .swell(2, 0.7)
            .sweep(0.8),
        events(burst(1500.0, 3500.0, 2.0), 420, (0.003, 0.03), 1.0),
        events(tone(Pitch::Hz(38.0, 60.0), 0.6, SINE), 2, (0.8, 4.0), 3.0).send(0.6),
    ],
);

pub const GARTEN: Scene = scene_of(
    1.0,
    &[
        low(Color::Pink, 900.0, 0.5).swell(4, 0.6).sweep(0.5),
        noise_layer(Color::White, HighPass, 2500.0, 0.7, 0.12).swell(5, 0.8),
        events(burst(3800.0, 4600.0, 8.0), 60, (0.02, 0.1), 0.5),
        events(
            tone(Pitch::Scale(19, 23), 1.18, SINE),
            16,
            (0.03, 0.14),
            1.4,
        )
        .send(0.5),
        events(tone(Pitch::Scale(17, 21), 0.9, SINE), 10, (0.04, 0.25), 1.2).send(0.5),
    ],
);

pub const FENSTER: Scene = scene_of(
    1.6,
    &[
        low(Color::Brown, 300.0, 1.0).swell(2, 0.3),
        low(Color::Pink, 700.0, 0.4).swell(3, 0.9).sweep(0.7),
        events(Sound::Voice { hz: (100.0, 210.0) }, 9, (0.4, 2.2), 2.0).send(0.8),
        events(tone(Pitch::Scale(5, 9), 1.0, SINE), 2, (0.1, 0.5), 0.4).send(1.0),
    ],
);

pub const BOHRKERN: Scene = scene_of(
    3.5,
    &[
        low(Color::Brown, 140.0, 1.0).swell(2, 0.4),
        drone_layer(41.2, &[1.0, 1.5], 2, 0.5),
        events(burst(900.0, 1800.0, 6.0), 14, (0.003, 0.05), 1.5).send(0.8),
        events(tone(Pitch::Scale(10, 17), 1.5, SINE), 9, (0.004, 0.18), 2.0).send(1.0),
    ],
);

pub const FEUER: Scene = scene_of(
    0.5,
    &[
        low(Color::Brown, 500.0, 1.0).swell(9, 0.35),
        low(Color::Pink, 1600.0, 0.25).swell(13, 0.6),
        events(burst(1200.0, 4500.0, 1.5), 330, (0.003, 0.02), 2.0).place(0.0, 0.5),
        events(burst(500.0, 1200.0, 3.0), 40, (0.003, 0.06), 2.4).place(0.0, 0.4),
    ],
);

pub const BRUECKE: Scene = scene_of(
    1.8,
    &[
        low(Color::Pink, 800.0, 0.7).swell(7, 0.3).sweep(0.3),
        noise_layer(Color::White, LowPass, 1400.0, 2.0, 0.2)
            .swell(11, 0.8)
            .sweep(0.6),
        drone_layer(98.0, &[1.0, 1.5, 2.01], 3, 0.5).swell(3, 0.6),
        noise_layer(Color::Pink, LowPass, 392.0, 14.0, 0.35)
            .swell(2, 0.9)
            .sweep(0.15),
        events(tone(Pitch::Scale(3, 8), 1.0, BELL), 3, (0.02, 1.5), 0.6).send(1.0),
    ],
);

pub const KLANGKARTE: Scene = scene_of(
    3.0,
    &[
        low(Color::Pink, 450.0, 0.8).swell(2, 0.6).sweep(1.0),
        noise_layer(Color::Pink, HighPass, 1200.0, 0.7, 0.2).swell(3, 0.8),
        events(tone(Pitch::Scale(8, 14), 1.0, BELL), 6, (0.01, 3.5), 1.6).send(1.0),
    ],
);

pub const STERNBILD: Scene = scene_of(
    3.0,
    &[
        low(Color::Brown, 250.0, 0.4),
        drone_layer(1046.5, &[1.0, 1.5, 2.0], 4, 0.14)
            .swell(3, 0.8)
            .send(0.5),
        events(burst(4200.0, 4400.0, 12.0), 120, (0.01, 0.05), 0.35)
            .steady(0.0, 0.1)
            .place(-0.6, 0.1),
        events(burst(3700.0, 3900.0, 12.0), 95, (0.01, 0.06), 0.25)
            .steady(0.3, 0.2)
            .place(0.7, 0.1),
        events(tone(Pitch::Scale(18, 24), 1.0, SINE), 7, (0.5, 2.0), 0.4).send(1.0),
    ],
);

pub const ECHOLOT: Scene = scene_of(
    4.0,
    &[
        low(Color::Brown, 220.0, 1.0).swell(3, 0.5),
        low(Color::Pink, 600.0, 0.25).swell(5, 0.7).sweep(0.6),
        events(
            tone(Pitch::Scale(15, 15), 0.995, SINE),
            4,
            (0.008, 1.2),
            2.6,
        )
        .steady(0.2, 0.0)
        .place(0.0, 0.5)
        .send(1.0),
        events(
            tone(Pitch::Hz(300.0, 800.0), 2.2, SINE),
            70,
            (0.01, 0.06),
            0.6,
        ),
    ],
);

pub const BONSAI: Scene = scene_of(
    1.2,
    &[
        noise_layer(Color::White, LowPass, 1100.0, 1.0, 0.3).swell(17, 0.3),
        low(Color::Pink, 500.0, 0.4).swell(3, 0.7),
        events(
            tone(Pitch::Hz(500.0, 1300.0), 1.4, SINE),
            190,
            (0.005, 0.05),
            0.5,
        )
        .place(-0.3, 0.3),
        events(tone(Pitch::Scale(7, 7), 0.96, BELL), 4, (0.003, 0.3), 3.0)
            .steady(0.5, 0.05)
            .place(0.3, 0.0)
            .send(0.6),
    ],
);

pub const HAIKU: Scene = scene_of(
    2.5,
    &[
        low(Color::Pink, 600.0, 0.4),
        noise_layer(Color::Pink, HighPass, 1800.0, 0.7, 0.07).swell(2, 0.9),
        events(tone(Pitch::Scale(14, 14), 1.7, SINE), 1, (0.005, 0.25), 4.0)
            .place(0.2, 0.0)
            .send(1.0),
    ],
);
