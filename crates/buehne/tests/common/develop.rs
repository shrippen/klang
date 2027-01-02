//! The development as the reference has it, worked out here on its own: AgX (Troy
//! Sobotka) as three.js's `AgXToneMapping` (MIT) gives it, with klang's look, then the
//! sRGB curve.

use klang_buehne::glam::{Mat3, Vec3, vec3};

const TO_REC2020: [[f32; 3]; 3] = [
    [0.6274, 0.0691, 0.0164],
    [0.3293, 0.9195, 0.0880],
    [0.0433, 0.0113, 0.8956],
];
const FROM_REC2020: [[f32; 3]; 3] = [
    [1.6605, -0.1246, -0.0182],
    [-0.5876, 1.1329, -0.1006],
    [-0.0728, -0.0083, 1.1187],
];
const INSET: [[f32; 3]; 3] = [
    [0.856_627_2, 0.137_318_97, 0.111_898_21],
    [0.095_121_24, 0.761_242, 0.076_799_42],
    [0.048_251_606, 0.101_439_04, 0.811_302_4],
];
const OUTSET: [[f32; 3]; 3] = [
    [1.127_100_6, -0.141_329_76, -0.141_329_76],
    [-0.110_606_64, 1.157_823_7, -0.110_606_64],
    [-0.016_493_939, -0.016_493_939, 1.251_936_4],
];
const MIN_EV: f32 = -12.47393;
const MAX_EV: f32 = 4.026069;
/// The contrast curve, highest power first.
const CURVE: [f32; 7] = [15.5, -40.14, 31.96, -6.868, 0.4298, 0.1191, -0.00232];
const GAMMA: f32 = 2.2;
/// The look: Blender's "Punchy", its light given back in stops before the curve.
const STOPS: f32 = 0.6;
const POWER: f32 = 1.35;
const SATURATION: f32 = 1.4;
const LUMA: Vec3 = vec3(0.2126, 0.7152, 0.0722);

fn columns(m: [[f32; 3]; 3]) -> Mat3 {
    Mat3::from_cols_array_2d(&m)
}

fn curve(x: f32) -> f32 {
    CURVE.iter().fold(0.0, |sum, c| sum * x + c)
}

/// Linear light of the screen, 0..1, for linear light of the scene.
pub fn mapped(light: Vec3) -> Vec3 {
    let inset = columns(INSET) * (columns(TO_REC2020) * light);
    let [x, y, z] = inset.to_array().map(|v| {
        let ev = (v.max(1e-10).log2() + STOPS - MIN_EV) / (MAX_EV - MIN_EV);
        curve(ev.clamp(0.0, 1.0))
    });
    let graded = vec3(x, y, z).max(Vec3::ZERO).powf(POWER);
    let looked = Vec3::splat(graded.dot(LUMA)).lerp(graded, SATURATION);
    let out = (columns(OUTSET) * looked).max(Vec3::ZERO);
    let linear = out.powf(GAMMA);
    (columns(FROM_REC2020) * linear).clamp(Vec3::ZERO, Vec3::ONE)
}

/// The same as the screen's sRGB bytes, before vignette and grain.
pub fn shown(light: Vec3) -> [f32; 3] {
    mapped(light).to_array().map(|v| encode(v) * 255.0)
}

/// `mapped` undone: the light of the scene for light of the screen.
pub fn unmapped(screen: Vec3) -> Vec3 {
    let linear = columns(FROM_REC2020).inverse() * screen;
    let coded = linear.max(Vec3::ZERO).powf(1.0 / GAMMA);
    let looked = columns(OUTSET).inverse() * coded;
    // The brightness is the same before and after the colour was pushed.
    let grey = Vec3::splat(looked.dot(LUMA));
    let graded = grey.lerp(looked, SATURATION.recip());
    let shaped = graded.max(Vec3::ZERO).powf(POWER.recip());
    let [x, y, z] = shaped.to_array().map(|v| {
        // The curve only rises: halve to where it gives `v`.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..30 {
            let middle = (low + high) * 0.5;
            if curve(middle) < v {
                low = middle;
            } else {
                high = middle;
            }
        }
        (low * (MAX_EV - MIN_EV) + MIN_EV - STOPS).exp2()
    });
    columns(TO_REC2020).inverse() * (columns(INSET).inverse() * vec3(x, y, z))
}

pub fn decode(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn encode(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
