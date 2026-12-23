//! The body, and pads that breathe like one.

use super::super::events::Pitch;
use super::super::synth::{Color, drone_layer, low, noise_layer};
use super::{SINE, Scene, WARM, events, scene_of, tone};
use crate::settings::FilterKind::{HighPass, LowPass};

/// Heartbeats per loop, about 56 a minute.
const BEATS: u32 = 26;
/// Breaths per loop.
const BREATHS: u32 = 5;

pub const PULS: Scene = scene_of(
    0.8,
    &[
        events(
            tone(Pitch::Hz(62.0, 64.0), 0.7, WARM),
            BEATS,
            (0.015, 0.22),
            2.4,
        )
        .steady(0.0, 0.0)
        .place(0.0, 0.0),
        events(
            tone(Pitch::Hz(74.0, 76.0), 0.7, WARM),
            BEATS,
            (0.012, 0.18),
            1.6,
        )
        .steady(0.28, 0.0)
        .place(0.0, 0.0),
        drone_layer(130.81, &[1.0, 1.5, 2.0], 2, 0.45)
            .swell(2, 0.3)
            .send(0.5),
        low(Color::Pink, 500.0, 0.15),
    ],
);

pub const SCHAERFE: Scene = scene_of(
    2.5,
    &[
        drone_layer(261.63, &[1.0, 1.5], 3, 0.7).send(0.5),
        drone_layer(523.25, &[1.0, 1.25, 2.0, 3.0], 5, 0.5)
            .swell(1, 1.0)
            .send(0.6),
        noise_layer(Color::Pink, LowPass, 1200.0, 2.0, 0.3)
            .swell(1, 0.5)
            .sweep(1.8),
        events(tone(Pitch::Scale(20, 23), 1.0, SINE), 8, (0.3, 1.5), 0.3).send(1.0),
    ],
);

pub const HAUT: Scene = scene_of(
    0.4,
    &[
        low(Color::Pink, 800.0, 0.6)
            .swell(BREATHS + 2, 0.9)
            .sweep(0.6),
        noise_layer(Color::White, HighPass, 2200.0, 0.7, 0.07).swell(BREATHS + 2, 1.0),
        events(tone(Pitch::Scale(0, 0), 0.92, WARM), 34, (0.08, 0.4), 1.5)
            .steady(0.0, 0.02)
            .place(0.0, 0.3),
        drone_layer(98.0, SINE, 4, 0.4).swell(3, 0.5),
    ],
);

pub const ATEMZUG: Scene = scene_of(
    1.5,
    &[
        noise_layer(Color::Pink, LowPass, 750.0, 1.5, 1.0)
            .swell(BREATHS, 0.96)
            .sweep(0.8),
        drone_layer(65.41, &[1.0, 2.0, 3.0], 1, 0.35),
        drone_layer(196.0, &[1.0, 2.0], 2, 0.12)
            .swell(BREATHS, 0.6)
            .send(0.6),
    ],
);
