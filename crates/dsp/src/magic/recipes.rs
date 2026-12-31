//! The variants as values only.
//!
//! ```text
//!  Room:   pre-delay ─▶ early taps ─▶ diffusion ─▶ 16 lines (decay per band, slow wobble)
//!  Recipe: Room + colour (4 EQ bands) + width + drive + levels of direct sound and reverb
//! ```

use crate::settings::{Band, FilterKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Room,
    Hall,
    Cathedral,
    NextDoor,
    OldRecord,
    Dream,
}

impl Variant {
    pub const ALL: [Variant; 6] = [
        Variant::Room,
        Variant::Hall,
        Variant::Cathedral,
        Variant::NextDoor,
        Variant::OldRecord,
        Variant::Dream,
    ];
}

/// The reverb's room.
pub(super) struct Room {
    /// Silence before the first reflection.
    pub(super) pre_ms: f32,
    /// Stretches the early taps: 1 puts the last about 42 ms after the first sound.
    pub(super) early_scale: f32,
    /// Level of the early taps against the tail.
    pub(super) early: f32,
    /// Shortest and longest of the delay lines.
    pub(super) line_ms: [f32; 2],
    /// Reverb time (60 dB) of lows, mids and highs, in seconds.
    pub(super) t60: [f32; 3],
    /// How far and how fast the line lengths wobble; this keeps the tail from ringing.
    pub(super) wobble_ms: f32,
    pub(super) wobble_hz: f32,
}

/// One variant at amount 1.
pub(super) struct Recipe {
    pub(super) room: Room,
    /// Colour of direct sound and reverb; every band's gain scales with the amount.
    pub(super) bands: [Band; 4],
    pub(super) width: f32,
    /// Share of the soft clipper.
    pub(super) drive: f32,
    pub(super) direct_db: f32,
    pub(super) wet_db: f32,
}

const fn band(kind: FilterKind, hz: f32, gain_db: f32, q: f32) -> Band {
    Band {
        kind,
        hz,
        gain_db,
        q,
    }
}

const fn low(hz: f32, gain_db: f32) -> Band {
    band(FilterKind::LowShelf, hz, gain_db, 0.707)
}

const fn high(hz: f32, gain_db: f32) -> Band {
    band(FilterKind::HighShelf, hz, gain_db, 0.707)
}

const fn peak(hz: f32, gain_db: f32, q: f32) -> Band {
    band(FilterKind::Peak, hz, gain_db, q)
}

/// A band that does nothing.
const FLAT: Band = peak(1000.0, 0.0, 1.0);

static ROOM: Recipe = Recipe {
    room: Room {
        pre_ms: 3.0,
        early_scale: 0.5,
        early: 0.9,
        line_ms: [11.0, 37.0],
        t60: [0.5, 0.45, 0.25],
        wobble_ms: 0.08,
        wobble_hz: 0.7,
    },
    bands: [low(200.0, 1.5), high(5000.0, -2.5), FLAT, FLAT],
    width: 1.0,
    drive: 0.0,
    direct_db: 0.0,
    wet_db: -8.0,
};

static HALL: Recipe = Recipe {
    room: Room {
        pre_ms: 22.0,
        early_scale: 1.2,
        early: 0.5,
        line_ms: [31.0, 83.0],
        t60: [2.3, 2.0, 1.1],
        wobble_ms: 0.15,
        wobble_hz: 0.5,
    },
    bands: [high(8000.0, -1.0), FLAT, FLAT, FLAT],
    width: 1.1,
    drive: 0.0,
    direct_db: -1.0,
    wet_db: -6.0,
};

static CATHEDRAL: Recipe = Recipe {
    room: Room {
        pre_ms: 45.0,
        early_scale: 2.2,
        early: 0.35,
        line_ms: [53.0, 149.0],
        t60: [6.0, 5.0, 2.0],
        wobble_ms: 0.25,
        wobble_hz: 0.35,
    },
    bands: [high(3000.0, -4.0), low(120.0, -2.0), FLAT, FLAT],
    width: 1.15,
    drive: 0.0,
    direct_db: -2.0,
    wet_db: -4.0,
};

static NEXT_DOOR: Recipe = Recipe {
    room: Room {
        pre_ms: 2.0,
        early_scale: 0.7,
        early: 0.8,
        line_ms: [13.0, 41.0],
        t60: [0.7, 0.5, 0.25],
        wobble_ms: 0.08,
        wobble_hz: 0.6,
    },
    bands: [
        high(700.0, -15.0),
        high(2200.0, -14.0),
        peak(220.0, 3.0, 0.8),
        low(60.0, -3.0),
    ],
    width: 0.35,
    drive: 0.0,
    direct_db: 0.0,
    wet_db: -9.0,
};

static OLD_RECORD: Recipe = Recipe {
    room: Room {
        pre_ms: 1.0,
        early_scale: 0.35,
        early: 1.0,
        line_ms: [9.0, 29.0],
        t60: [0.35, 0.38, 0.25],
        wobble_ms: 0.05,
        wobble_hz: 0.8,
    },
    bands: [
        low(220.0, -10.0),
        high(4500.0, -13.0),
        peak(1100.0, 2.5, 0.7),
        peak(300.0, 2.0, 1.0),
    ],
    width: 0.2,
    drive: 0.8,
    direct_db: 0.0,
    wet_db: -18.0,
};

static DREAM: Recipe = Recipe {
    room: Room {
        pre_ms: 60.0,
        early_scale: 1.8,
        early: 0.2,
        line_ms: [41.0, 127.0],
        t60: [7.0, 8.0, 4.5],
        wobble_ms: 0.9,
        wobble_hz: 0.45,
    },
    bands: [low(150.0, -3.0), high(6000.0, 1.5), FLAT, FLAT],
    width: 1.5,
    drive: 0.0,
    direct_db: -3.0,
    wet_db: -3.0,
};

impl Variant {
    pub(super) fn recipe(self) -> &'static Recipe {
        match self {
            Variant::Room => &ROOM,
            Variant::Hall => &HALL,
            Variant::Cathedral => &CATHEDRAL,
            Variant::NextDoor => &NEXT_DOOR,
            Variant::OldRecord => &OLD_RECORD,
            Variant::Dream => &DREAM,
        }
    }
}
