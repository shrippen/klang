//! Second-order ambisonics: a direction as nine gains, one per spherical harmonic, the
//! way Steam Audio encodes it (ACN order, orthonormal, `1 / (2·√π)` for the first). A bus
//! of these nine channels holds every point around the listener at once; one decoder turns
//! it into what two ears hear.
//!
//! ```text
//!  ambisonic axes:  X ahead (our +y), Y left (our -x), Z up (our +z)
//!  ACN:  0 W │ 1 Y  2 Z  3 X │ 4 XY  5 YZ  6 3Z²-1  7 XZ  8 X²-Y²
//! ```

use crate::place::Position;

/// Channels of a second-order bus.
pub const CHANNELS: usize = 9;

/// `1 / (2·√π)`: order 0.
const C0: f32 = 0.282_094_8;
/// `√3 / (2·√π)`: order 1.
const C1: f32 = 0.488_602_5;
/// `√15 / (2·√π)`: the products of two axes.
const C2: f32 = 1.092_548_4;
/// `√5 / (4·√π)`: up and down.
const C6: f32 = 0.315_391_57;
/// `√15 / (4·√π)`: ahead against sideways.
const C8: f32 = 0.546_274_2;

/// The nine gains of a sound from `position`; from the listener's own spot, order 0 only.
pub fn encode(position: Position) -> [f32; CHANNELS] {
    let length = position.distance();
    if length <= f32::EPSILON {
        return [C0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    }
    let (x, y, z) = (
        position.y / length,
        -position.x / length,
        position.z / length,
    );
    [
        C0,
        C1 * y,
        C1 * z,
        C1 * x,
        C2 * x * y,
        C2 * y * z,
        C6 * (3.0 * z * z - 1.0),
        C2 * x * z,
        C8 * (x * x - y * y),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_is_negative_y() {
        let right = encode(Position {
            x: 2.0,
            y: 0.0,
            z: 0.0,
        });
        assert!((right[1] + C1).abs() < 1e-6);
        assert!((right[8] + C8).abs() < 1e-6);
        assert!(right[3].abs() < 1e-6);
    }
}
