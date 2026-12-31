//! Machines and things that keep time.

use super::super::events::{Pitch, Sound};
use super::super::synth::{Color, drone_layer, low, noise_layer};
use super::{SINE, Scene, WARM, burst, events, scene_of, tone};
use crate::settings::FilterKind::{HighPass, LowPass};

/// Turns of a record in one loop at 33⅓ rpm, rounded.
const TURNS: u32 = 16;

pub const DIEEINE: Scene = scene_of(
    0.0,
    &[
        noise_layer(Color::Pink, HighPass, 700.0, 0.7, 0.11).swell(TURNS, 0.4),
        drone_layer(50.0, &[1.0, 2.0, 3.0], 0, 0.45),
        events(burst(900.0, 3000.0, 1.5), TURNS, (0.003, 0.025), 2.6)
            .steady(0.0, 0.0)
            .place(0.1, 0.0),
        events(burst(700.0, 2000.0, 1.5), TURNS, (0.003, 0.02), 1.5)
            .steady(0.37, 0.0)
            .place(-0.2, 0.0),
        events(burst(1000.0, 5000.0, 1.0), 150, (0.003, 0.008), 1.0),
    ],
);

/// Between the stations: the hiss of a receiver being turned.
pub const GLOBUS: Scene = scene_of(
    0.0,
    &[
        noise_layer(Color::Pink, LowPass, 2400.0, 0.8, 0.3)
            .swell(3, 0.6)
            .sweep(0.7),
        events(
            tone(Pitch::Hz(600.0, 1600.0), 1.6, SINE),
            3,
            (0.6, 1.4),
            0.25,
        ),
    ],
);

pub const FUNKPEILUNG: Scene = scene_of(
    1.0,
    &[
        noise_layer(Color::White, LowPass, 1800.0, 1.5, 0.4)
            .swell(5, 0.5)
            .sweep(0.9),
        low(Color::Pink, 600.0, 0.3),
        events(
            tone(Pitch::Hz(500.0, 1100.0), 2.4, SINE),
            4,
            (1.0, 2.5),
            0.5,
        ),
        events(
            tone(Pitch::Hz(1400.0, 2200.0), 0.5, SINE),
            3,
            (0.8, 2.0),
            0.3,
        ),
        events(Sound::Morse { hz: 784.0 }, 3, (0.02, 4.0), 0.5)
            .steady(0.3, 0.2)
            .place(0.4, 0.3),
    ],
);

pub const PENDEL: Scene = scene_of(
    1.8,
    &[
        low(Color::Brown, 250.0, 0.25),
        events(
            tone(Pitch::Scale(10, 10), 1.0, SINE),
            24,
            (0.004, 0.25),
            1.0,
        )
        .steady(0.0, 0.0)
        .place(-0.8, 0.0)
        .send(0.6),
        events(
            tone(Pitch::Scale(11, 11), 1.0, SINE),
            25,
            (0.004, 0.25),
            1.0,
        )
        .steady(0.0, 0.0)
        .place(-0.4, 0.0)
        .send(0.6),
        events(
            tone(Pitch::Scale(12, 12), 1.0, SINE),
            26,
            (0.004, 0.25),
            1.0,
        )
        .steady(0.0, 0.0)
        .place(0.0, 0.0)
        .send(0.6),
        events(
            tone(Pitch::Scale(13, 13), 1.0, SINE),
            27,
            (0.004, 0.25),
            1.0,
        )
        .steady(0.0, 0.0)
        .place(0.4, 0.0)
        .send(0.6),
        events(
            tone(Pitch::Scale(14, 14), 1.0, SINE),
            28,
            (0.004, 0.25),
            1.0,
        )
        .steady(0.0, 0.0)
        .place(0.8, 0.0)
        .send(0.6),
    ],
);

pub const WARP: Scene = scene_of(
    1.5,
    &[
        low(Color::Brown, 200.0, 0.8),
        drone_layer(55.0, &[1.0, 2.0, 3.0, 4.0], 6, 0.9),
        noise_layer(Color::Pink, LowPass, 700.0, 4.0, 0.45)
            .swell(1, 0.6)
            .sweep(1.8),
        drone_layer(220.0, &[1.0, 1.5], 9, 0.15).swell(1, 0.9),
    ],
);

pub const DECK: Scene = scene_of(
    0.0,
    &[
        noise_layer(Color::White, HighPass, 1500.0, 0.7, 0.12),
        drone_layer(100.0, &[1.0, 1.5, 3.0], 1, 0.5).swell(47, 0.12),
        events(burst(1400.0, 1600.0, 4.0), 40, (0.003, 0.03), 2.0)
            .steady(0.5, 0.01)
            .place(-0.5, 0.0),
    ],
);

pub const GEIGER: Scene = scene_of(
    0.3,
    &[
        drone_layer(100.0, &[1.0, 3.0, 5.0, 7.0], 0, 0.45),
        low(Color::Pink, 400.0, 0.2),
        events(burst(1800.0, 3200.0, 2.0), 75, (0.003, 0.012), 2.2),
    ],
);

pub const WEBSTUHL: Scene = scene_of(
    0.9,
    &[
        low(Color::Pink, 900.0, 0.2),
        events(
            tone(Pitch::Hz(150.0, 170.0), 0.8, WARM),
            16,
            (0.004, 0.15),
            2.0,
        )
        .steady(0.0, 0.0)
        .place(-0.4, 0.0)
        .send(0.4),
        events(
            tone(Pitch::Hz(210.0, 230.0), 0.8, WARM),
            16,
            (0.004, 0.12),
            1.7,
        )
        .steady(0.5, 0.0)
        .place(0.4, 0.0)
        .send(0.4),
        events(BRUSH_OF_SHUTTLE, 16, (0.2, 0.35), 0.6).steady(0.25, 0.0),
        events(burst(800.0, 1200.0, 4.0), 64, (0.003, 0.03), 0.5).steady(0.0, 0.03),
    ],
);

const BRUSH_OF_SHUTTLE: Sound = Sound::Scratch {
    hz: (900.0, 1500.0),
    strokes: 2.0,
};

pub const FAHRZEIT: Scene = scene_of(
    0.3,
    &[
        low(Color::Brown, 450.0, 1.0).swell(19, 0.15),
        low(Color::Pink, 1300.0, 0.3).swell(3, 0.3),
        drone_layer(73.4, &[1.0, 2.0, 3.0], 5, 0.5).swell(2, 0.3),
        low(Color::Pink, 2200.0, 0.55).swell(3, 1.0),
    ],
);
