//! Draft: who waits on the platforms. Each a person of their own, dressed for the world
//! (`KLANG_DRESS`: coast, alps, fair), breathing and turning the head to the train.
//!
//! ```text
//!  who (build, pose, colours) + dress ─► body mesh (feet at 0) + head mesh (neck at 0)
//!  shader: home.z 3 breathes and shifts its weight, 4 turns by home.w (the way it faces)
//! ```

mod body;

use glam::{Vec3, vec2, vec3, vec4};

use self::body::{Face, Hair, Ring, Skin, arc, hair, head, ring};
use super::build::{Place, at, platform, turned};
use super::world::TRACK;
use crate::mesh::hash;
use crate::props::{Layer, Props};

#[derive(Clone, Copy)]
enum Dress {
    Coast,
    Alps,
    Fair,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Who {
    OldMan,
    Woman,
    Traveller,
    Reader,
    Child,
    Stout,
}

const BODY: f32 = 3.0;
const HEAD: f32 = 4.0;
const FLOOR: f32 = -1.28;
/// Heads a touch larger than life: seen from the window they read better.
const HEAD_SIZE: f32 = 1.07;

/// Joints of one who stands or sits, facing +z, feet at y = 0.
struct Pose {
    hips: [Vec3; 2],
    knees: [Vec3; 2],
    feet: [Vec3; 2],
    pelvis: Vec3,
    chest: Vec3,
    neck: Vec3,
    shoulders: [Vec3; 2],
    elbows: [Vec3; 2],
    wrists: [Vec3; 2],
}

/// Standing with the weight on the left leg; `lean` bows the back.
fn standing(height: f32, lean: f32) -> Pose {
    let k = height / 1.75;
    let p = |x: f32, y: f32, z: f32| vec3(x, y, z) * k;
    Pose {
        hips: [p(-0.1, 0.94, 0.0), p(0.075, 0.915, 0.0)],
        knees: [p(-0.105, 0.51, 0.01), p(0.12, 0.5, 0.075)],
        feet: [p(-0.11, 0.075, -0.01), p(0.17, 0.075, 0.1)],
        pelvis: p(-0.03, 0.98, 0.0),
        chest: p(-0.012, 1.28, lean * 0.5),
        neck: p(0.0, 1.49, lean),
        shoulders: [p(-0.185, 1.405, lean * 0.8), p(0.185, 1.43, lean * 0.8)],
        elbows: [p(-0.235, 1.12, -0.04), p(0.245, 1.14, -0.02)],
        wrists: [p(-0.215, 0.885, 0.07), p(0.265, 0.885, 0.05)],
    }
}

/// On a bench 0.47 high, a book in both hands.
fn sitting() -> Pose {
    Pose {
        hips: [vec3(-0.1, 0.56, 0.0), vec3(0.1, 0.56, 0.0)],
        knees: [vec3(-0.11, 0.57, 0.42), vec3(0.13, 0.58, 0.4)],
        feet: [vec3(-0.12, 0.075, 0.43), vec3(0.12, 0.075, 0.5)],
        pelvis: vec3(0.0, 0.6, 0.0),
        chest: vec3(0.0, 0.89, 0.0),
        neck: vec3(0.0, 1.09, 0.035),
        shoulders: [vec3(-0.175, 1.01, 0.02), vec3(0.175, 1.01, 0.02)],
        elbows: [vec3(-0.25, 0.75, 0.05), vec3(0.25, 0.75, 0.05)],
        wrists: [vec3(-0.11, 0.78, 0.27), vec3(0.11, 0.78, 0.27)],
    }
}

struct Outfit {
    top: Vec3,
    legs: Vec3,
    shoes: Vec3,
    scarf: Option<Vec3>,
    hat: Hat,
    cut: Cut,
    /// The shirt or the belt.
    under: Vec3,
    /// Where the coat ends, as a share of hip height.
    hem: f32,
    /// Thick clothes stand off the body.
    thick: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    Closed,
    Open,
    Belted,
}

#[derive(Clone, Copy)]
enum Hat {
    None,
    Cap(Vec3),
    Beanie(Vec3),
    Hood(Vec3),
}

const CREAM: Vec3 = vec3(0.5, 0.42, 0.28);
const OCHRE: Vec3 = vec3(0.55, 0.3, 0.02);
const NAVY: Vec3 = vec3(0.02, 0.05, 0.12);
const RED: Vec3 = vec3(0.32, 0.03, 0.025);
const OLIVE: Vec3 = vec3(0.09, 0.1, 0.035);
const GREY: Vec3 = vec3(0.11, 0.11, 0.12);
const TEAL: Vec3 = vec3(0.02, 0.16, 0.17);
const PLUM: Vec3 = vec3(0.13, 0.035, 0.11);
const JEANS: Vec3 = vec3(0.035, 0.07, 0.15);
const DARK: Vec3 = vec3(0.02, 0.02, 0.025);
const BROWN: Vec3 = vec3(0.08, 0.04, 0.02);

fn plain(top: Vec3, legs: Vec3, hem: f32, hat: Hat) -> Outfit {
    Outfit { top, legs, shoes: DARK, scarf: None, hat, cut: Cut::Closed, under: CREAM, hem, thick: 1.0 }
}

/// By the sea: rain coats and hoods.
fn coast(who: Who) -> Outfit {
    match who {
        Who::OldMan => plain(NAVY, GREY, 0.55, Hat::Cap(DARK)),
        Who::Woman => plain(OCHRE, JEANS, 0.68, Hat::Hood(OCHRE)),
        Who::Traveller => Outfit { cut: Cut::Open, ..plain(OLIVE, DARK, 0.7, Hat::None) },
        Who::Reader => Outfit { cut: Cut::Belted, under: DARK, ..plain(RED, NAVY, 0.6, Hat::None) },
        Who::Child => Outfit { shoes: RED, ..plain(OCHRE, JEANS, 0.72, Hat::Hood(OCHRE)) },
        Who::Stout => Outfit { cut: Cut::Open, ..plain(TEAL, GREY, 0.62, Hat::None) },
    }
}

/// In the mountains: thick jackets, scarves, caps of wool.
fn alps(who: Who) -> Outfit {
    let (top, wool) = match who {
        Who::OldMan => (OLIVE, GREY),
        Who::Woman => (RED, CREAM),
        Who::Traveller => (NAVY, RED),
        Who::Reader => (PLUM, OCHRE),
        Who::Child => (TEAL, RED),
        Who::Stout => (GREY, TEAL),
    };
    let hat = if who == Who::Traveller { Hat::None } else { Hat::Beanie(wool) };
    Outfit { scarf: Some(wool), thick: 1.14, shoes: BROWN, ..plain(top, DARK, 0.86, hat) }
}

/// At the fair: colours.
fn fair(who: Who) -> Outfit {
    match who {
        Who::OldMan => Outfit { scarf: Some(RED), ..plain(BROWN, GREY, 0.6, Hat::Cap(OLIVE)) },
        Who::Woman => Outfit { cut: Cut::Belted, under: BROWN, ..plain(PLUM, JEANS, 0.88, Hat::None) },
        Who::Traveller => Outfit { cut: Cut::Open, under: TEAL, ..plain(GREY, DARK, 0.8, Hat::None) },
        Who::Reader => Outfit { scarf: Some(OCHRE), ..plain(TEAL, PLUM, 0.62, Hat::None) },
        Who::Child => Outfit { scarf: Some(CREAM), ..plain(RED, JEANS, 0.85, Hat::Beanie(TEAL)) },
        Who::Stout => plain(OCHRE, NAVY, 0.82, Hat::Cap(RED)),
    }
}

fn outfit(who: Who, dress: Dress) -> Outfit {
    match dress {
        Dress::Coast => coast(who),
        Dress::Alps => alps(who),
        Dress::Fair => fair(who),
    }
}

struct Person {
    pose: Pose,
    /// Half widths round the body.
    girth: f32,
    face: Face,
    hair: Hair,
    hair_colour: Vec3,
    head_size: f32,
    wear: Outfit,
}

fn person(who: Who, dress: Dress) -> Person {
    let c = |r: f32, g: f32, b: f32| vec3(r, g, b);
    let (pose, girth, skin, hair_kind, hair_colour, head_size) = match who {
        Who::OldMan => (standing(1.68, 0.07), 1.02, c(0.55, 0.3, 0.21), Hair::Beard, c(0.45, 0.43, 0.4), 1.0),
        Who::Woman => (standing(1.7, 0.0), 0.88, c(0.66, 0.4, 0.28), Hair::Tail, c(0.2, 0.07, 0.02), 0.97),
        Who::Traveller => (standing(1.83, 0.01), 1.06, c(0.19, 0.085, 0.045), Hair::Short, c(0.012, 0.009, 0.008), 1.02),
        Who::Reader => (sitting(), 0.92, c(0.4, 0.2, 0.11), Hair::Long, c(0.025, 0.014, 0.01), 0.97),
        Who::Child => (standing(1.17, 0.0), 0.72, c(0.64, 0.37, 0.26), Hair::Long, c(0.42, 0.24, 0.07), 0.9),
        Who::Stout => (standing(1.72, -0.01), 1.3, c(0.5, 0.26, 0.16), Hair::Curls, c(0.14, 0.045, 0.015), 1.02),
    };
    let face = Face {
        skin,
        iris: c(0.03, 0.025, 0.02),
        brow: hair_colour * 0.6,
        lips: skin * c(0.85, 0.55, 0.6),
        jaw: match who {
            Who::OldMan | Who::Traveller => 1.15,
            Who::Stout => 1.2,
            _ => 0.93,
        },
        nose: match who {
            Who::OldMan => 1.35,
            Who::Traveller => 1.2,
            Who::Child | Who::Woman => 0.8,
            _ => 1.0,
        },
    };
    Person { pose, girth, face, hair: hair_kind, hair_colour, head_size, wear: outfit(who, dress) }
}

fn legs(out: &mut Skin, one: &Person) {
    let (pose, wear) = (&one.pose, &one.wear);
    let w = one.girth.sqrt();
    for i in 0..2 {
        let (hip, knee, foot) = (pose.hips[i], pose.knees[i], pose.feet[i]);
        out.loft(
            &[
                ring(hip - Vec3::Y * 0.02, 0.07 * w, 0.07 * w, 0.02),
                ring(hip.lerp(knee, 0.5) - Vec3::Z * 0.012, 0.066 * w, 0.064 * w, 0.04),
                ring(knee.lerp(hip, 0.08), 0.058 * w, 0.062 * w, 0.09),
                ring(knee.lerp(foot, 0.3), 0.061 * w, 0.065 * w, 0.02),
                ring(foot.lerp(knee, 0.16), 0.049, 0.052, 0.11),
                ring(foot.lerp(knee, 0.02), 0.057, 0.06, 0.06),
            ],
            24,
            wear.legs,
        );
        let turn = if i == 0 { -0.12 } else { 0.3 };
        out.shoe(foot, turn, wear.shoes);
    }
}

/// The coat or jacket: from the collar over the hips to its hem, with a seam and buttons.
fn coat(out: &mut Skin, one: &Person) {
    let (pose, wear) = (&one.pose, &one.wear);
    let g = one.girth * wear.thick;
    let seated = pose.knees[0].z > 0.2;
    let tall = pose.neck.y - pose.pelvis.y;
    let hem_y = (pose.pelvis.y * wear.hem).max(if seated { pose.pelvis.y - 0.04 } else { 0.0 });
    let belly = if one.girth > 1.2 { 0.035 } else { 0.0 };
    let low = vec3(pose.pelvis.x, hem_y, pose.pelvis.z + if seated { 0.0 } else { 0.022 });
    let waist = pose.pelvis.lerp(pose.chest, 0.3) + Vec3::Z * belly;
    let top = pose.neck - Vec3::Y * tall * 0.1;
    let skirt = if seated { 1.0 } else { 1.0 + (1.0 - wear.hem) * 0.35 };
    let stations: [Ring; 7] = [
        ring(low, 0.192 * g * skirt, 0.152 * g * skirt, 0.1),
        ring(low.lerp(waist, 0.45), 0.175 * g, 0.132 * g + belly, 0.06),
        ring(waist, 0.14 * g, 0.102 * g + belly, 0.09),
        ring(pose.chest, 0.165 * g, 0.115 * g, 0.025),
        ring(pose.chest.lerp(top, 0.65), 0.182 * g, 0.106 * g, 0.015),
        ring(top + Vec3::Y * 0.012, 0.128 * g.sqrt(), 0.08 * g.sqrt(), 0.01),
        ring(pose.neck + Vec3::Y * 0.02, 0.056, 0.056, 0.0),
    ];
    out.loft(&stations, 56, wear.top);
    // The hem, turned over.
    out.band(low + Vec3::Y * 0.006, vec2(0.19 * g * skirt, 0.15 * g * skirt), 0.009, wear.top * 0.8);
    // Collar, seam and buttons.
    out.band(pose.neck + Vec3::Y * 0.005, vec2(0.068, 0.066), 0.017, wear.top * 1.15);
    let front = |p: Vec3, deep: f32| p + Vec3::Z * (deep * 1.02);
    let seam = [
        front(pose.neck - Vec3::Y * 0.05, 0.078 * g.sqrt()),
        front(pose.chest.lerp(top, 0.3), 0.114 * g),
        front(waist, 0.1 * g + belly),
        front(low.lerp(waist, 0.45), 0.132 * g + belly),
        front(low, 0.152 * g * skirt),
    ];
    out.rod(&seam, 0.0055, wear.top * 0.55);
    for i in [1, 2, 3] {
        out.ball(seam[i] + vec3(0.022, 0.02, 0.0), vec3(0.022, 0.022, 0.012), wear.top * 0.35);
    }
    details(out, one, &seam, waist);
    if let Some(scarf) = wear.scarf {
        out.band(pose.neck + vec3(0.0, -0.005, 0.005), vec2(0.082, 0.078), 0.028, scarf);
        out.band(pose.neck + vec3(0.0, 0.03, 0.0), vec2(0.068, 0.068), 0.022, scarf * 0.85);
        let tail = [
            front(pose.neck, 0.075) + Vec3::X * 0.04,
            front(pose.chest.lerp(top, 0.6), 0.14 * g) + Vec3::X * 0.065,
            front(pose.chest, 0.135 * g) + Vec3::X * 0.075,
        ];
        out.loft(&tail.map(|p| ring(p, 0.04, 0.014, 0.12)), 16, scarf);
    }
}

/// What tells one coat from another: open over a shirt, pockets, a belt.
fn details(out: &mut Skin, one: &Person, seam: &[Vec3; 5], waist: Vec3) {
    let wear = &one.wear;
    let g = one.girth * wear.thick;
    if wear.cut == Cut::Open {
        let lift = Vec3::Z * 0.004;
        let shirt = [seam[0] + lift, seam[1] + lift, seam[2] + lift];
        let half = [0.028, 0.05, 0.012];
        out.loft(&std::array::from_fn::<Ring, 3, _>(|i| ring(shirt[i], half[i], 0.006, 0.02)), 16, wear.under);
        for side in [-1.0, 1.0] {
            let lapel = [0, 1, 2].map(|i| shirt[i] + Vec3::X * side * (half[i] + 0.008) + lift);
            out.rod(&lapel, 0.011, wear.top * 1.2);
        }
    }
    if wear.cut == Cut::Belted {
        out.band(waist, vec2(0.145 * g, 0.108 * g), 0.018, wear.under);
        out.block(waist + Vec3::Z * 0.118 * g, vec3(0.045, 0.04, 0.014), 0.005, vec3(0.3, 0.2, 0.06));
    }
    for side in [-1.0, 1.0] {
        let pocket = seam[3] + vec3(side * 0.095 * g, 0.03, -0.012);
        out.rod(&[pocket - vec3(0.038, side * 0.012, 0.0), pocket + vec3(0.038, side * 0.012, 0.0)], 0.009, wear.top * 0.65);
    }
}

/// Upper arm, forearm, cuff and hand; `curl` of each hand's fingers.
fn arms(out: &mut Skin, one: &Person, curl: [f32; 2]) {
    let (pose, wear) = (&one.pose, &one.wear);
    let w = one.girth.sqrt() * wear.thick;
    for i in 0..2 {
        let side = if i == 0 { -1.0 } else { 1.0 };
        let shoulder = pose.shoulders[i];
        let out_ = Vec3::X * side * (one.girth * wear.thick - 1.05).max(0.0) * 0.2;
        let (elbow, wrist) = (pose.elbows[i] + out_ * 0.7, pose.wrists[i] + out_);
        out.loft(
            &[
                ring(shoulder - vec3(side * 0.07, 0.015, 0.0), 0.035 * w, 0.045 * w, 0.0),
                ring(shoulder - vec3(side * 0.012, 0.036, 0.0), 0.05 * w, 0.053 * w, 0.02),
                ring(shoulder.lerp(elbow, 0.55), 0.048 * w, 0.049 * w, 0.03),
                ring(elbow, 0.043 * w, 0.045 * w, 0.13),
                ring(elbow.lerp(wrist, 0.35), 0.042 * w, 0.042 * w, 0.05),
                ring(wrist, 0.033 * w, 0.033 * w, 0.02),
            ],
            24,
            wear.top,
        );
        let way = (wrist - elbow).normalize();
        out.loft(
            &[ring(wrist - way * 0.035, 0.037 * w, 0.037 * w, 0.0), ring(wrist + way * 0.008, 0.035 * w, 0.035 * w, 0.0)],
            20,
            wear.top * 0.7,
        );
        out.hand(wrist, way, vec3(-side, 0.0, 0.25), curl[i], one.face.skin);
    }
}

/// What each carries.
fn carried(out: &mut Skin, who: Who, one: &Person) {
    let pose = &one.pose;
    let [left, right] = pose.wrists;
    let leather = vec3(0.11, 0.045, 0.018);
    let brass = vec3(0.3, 0.2, 0.06);
    match who {
        Who::OldMan => {
            let grip = right + vec3(0.0, -0.06, 0.02);
            out.rod(&[grip + vec3(0.0, 0.02, -0.04), grip + vec3(0.0, 0.03, 0.0), grip + vec3(0.01, -0.01, 0.025), vec3(grip.x + 0.04, 0.01, grip.z + 0.07)], 0.013, leather);
        }
        Who::Woman => {
            let back = pose.chest + vec3(0.0, -0.02, -0.18);
            out.block(back, vec3(0.27, 0.36, 0.14), 0.06, vec3(0.03, 0.07, 0.055));
            out.block(back + vec3(0.0, -0.07, -0.07), vec3(0.19, 0.15, 0.05), 0.022, vec3(0.04, 0.09, 0.07));
            for x in [-0.1, 0.1] {
                out.rod(&[back + vec3(x, 0.15, 0.04), pose.shoulders[0] * vec3(0.0, 1.0, 1.0) + vec3(x * 1.25, 0.045, 0.05), pose.chest + vec3(x * 1.2, 0.02, 0.11)], 0.014, vec3(0.02, 0.035, 0.03));
            }
        }
        Who::Traveller => {
            let case = vec3(right.x + 0.05, 0.3, right.z);
            out.block(case, vec3(0.19, 0.42, 0.56), 0.04, leather);
            for z in [-0.17, 0.17] {
                out.block(case + vec3(0.0, 0.0, z), vec3(0.198, 0.43, 0.045), 0.01, leather * 0.45);
                out.ball(case + vec3(0.1, 0.16, z), Vec3::splat(0.028), brass);
            }
            out.rod(&[case + vec3(0.0, 0.21, -0.08), vec3(case.x - 0.02, right.y - 0.07, case.z - 0.04), vec3(case.x - 0.02, right.y - 0.07, case.z + 0.04), case + vec3(0.0, 0.21, 0.08)], 0.013, leather * 0.5);
        }
        Who::Reader => {
            let book = (left + right) * 0.5 + vec3(0.0, 0.035, 0.055);
            for side in [-1.0, 1.0] {
                let turn = vec3(-0.75, 0.0, side * 0.12);
                out.placed(&crate::mesh::block(0.004), turned(book + vec3(side * 0.07, 0.0, 0.0), vec3(0.14, 0.012, 0.19), turn), vec3(0.14, 0.025, 0.02));
                out.placed(&crate::mesh::block(0.003), turned(book + vec3(side * 0.066, 0.008, 0.0), vec3(0.128, 0.008, 0.178), turn), vec3(0.62, 0.56, 0.42));
            }
        }
        Who::Child => {
            let top = left + vec3(-0.22, 1.0, 0.0);
            out.rod(&[left + vec3(0.0, -0.07, 0.0), left.lerp(top, 0.5) + vec3(0.04, 0.0, 0.0), top], 0.0035, Vec3::splat(0.5));
            out.ball(top + vec3(0.0, 0.14, 0.0), vec3(0.24, 0.3, 0.24), vec3(0.5, 0.03, 0.03));
            out.ball(top + vec3(0.0, -0.012, 0.0), vec3(0.035, 0.03, 0.035), vec3(0.3, 0.02, 0.02));
        }
        Who::Stout => {
            let bag = right + vec3(0.02, -0.24, 0.0);
            out.block(bag, vec3(0.12, 0.24, 0.32), 0.05, vec3(0.06, 0.02, 0.05));
            out.rod(&[bag + vec3(0.0, 0.11, -0.08), right + vec3(0.0, -0.08, 0.0), bag + vec3(0.0, 0.11, 0.08)], 0.01, vec3(0.04, 0.015, 0.03));
        }
    }
}

/// Hat or hood round the skull `c`.
fn hat(out: &mut Skin, c: Vec3, hat: Hat) {
    let p = |x: f32, y: f32, z: f32| c + vec3(x, y, z);
    match hat {
        Hat::None => {}
        Hat::Cap(colour) => {
            out.loft(
                &[ring(p(0.0, 0.055, -0.004), 0.091, 0.102, 0.0), ring(p(0.0, 0.1, -0.005), 0.092, 0.108, 0.04), ring(p(0.0, 0.128, -0.008), 0.05, 0.062, 0.02)],
                40,
                colour,
            );
            out.rod(&arc(p(0.0, 0.058, 0.02), vec2(0.078, 0.108), 0.2, 0.8), 0.011, colour * 0.7);
        }
        Hat::Beanie(colour) => {
            out.loft(
                &[
                    ring(p(0.0, 0.042, -0.006), 0.091, 0.103, 0.0),
                    ring(p(0.0, 0.09, -0.012), 0.084, 0.095, 0.03),
                    ring(p(0.0, 0.132, -0.022), 0.055, 0.062, 0.05),
                    ring(p(0.0, 0.152, -0.028), 0.015, 0.018, 0.0),
                ],
                40,
                colour,
            );
            out.band(p(0.0, 0.048, -0.006), vec2(0.091, 0.103), 0.014, colour * 0.75);
            out.ball(p(0.0, 0.166, -0.032), Vec3::splat(0.05), colour * 1.2);
        }
        Hat::Hood(colour) => {
            out.loft(
                &[
                    ring(p(0.0, -0.16, -0.05), 0.13, 0.085, 0.08),
                    ring(p(0.0, -0.06, -0.055), 0.115, 0.082, 0.06),
                    ring(p(0.0, 0.04, -0.04), 0.108, 0.095, 0.04),
                    ring(p(0.0, 0.105, -0.022), 0.082, 0.085, 0.03),
                    ring(p(0.0, 0.14, -0.02), 0.025, 0.035, 0.0),
                ],
                48,
                colour,
            );
            let rim: Vec<Vec3> = (0..=20)
                .map(|i| {
                    let turn = -2.5 + 5.0 * i as f32 / 20.0;
                    p(turn.sin() * 0.096, 0.005 + turn.cos() * 0.125, 0.052 - 0.02 * turn.abs())
                })
                .collect();
            out.rod(&rim, 0.014, colour * 0.85);
        }
    }
}

/// Body with feet at 0, and head with the neck at 0.
fn build(who: Who, dress: Dress) -> (Skin, Skin, Vec3) {
    let one = person(who, dress);
    let mut body = Skin::default();
    legs(&mut body, &one);
    coat(&mut body, &one);
    let curl = match who {
        Who::OldMan => [0.3, 1.0],
        Who::Child => [1.0, 0.2],
        Who::Reader => [0.6, 0.6],
        Who::Traveller | Who::Stout => [0.25, 1.0],
        Who::Woman => [0.3, 0.3],
    };
    arms(&mut body, &one, curl);
    carried(&mut body, who, &one);
    let neck = one.pose.neck;
    let mut top = Skin::default();
    let skull = vec3(0.0, 0.135, 0.008);
    top.loft(
        &[ring(vec3(0.0, -0.02, -0.005), 0.047, 0.047, 0.0), ring(vec3(0.0, 0.07, 0.004), 0.04, 0.042, 0.0)],
        20,
        one.face.skin * 0.92,
    );
    head(&mut top, skull, &one.face);
    let hooded = matches!(one.wear.hat, Hat::Hood(_));
    let covered = !matches!(one.wear.hat, Hat::None);
    let kind = if hooded || (covered && one.hair == Hair::Curls) { Hair::Short } else { one.hair };
    hair(&mut top, skull, kind, one.hair_colour);
    hat(&mut top, skull, one.wear.hat);
    // The head's own size, round the neck.
    for corner in &mut top.0.corners {
        corner.at *= one.head_size * HEAD_SIZE;
    }
    (body, top, neck)
}

fn asked() -> Dress {
    match std::env::var("KLANG_DRESS").as_deref() {
        Ok("alps") => Dress::Alps,
        Ok("fair") => Dress::Fair,
        _ => Dress::Coast,
    }
}

/// Where each waits (x, z) and which way they face; `KLANG_LINEUP` sets them side by side.
fn places() -> Vec<(Who, f32, f32, f32)> {
    let lineup = [Who::OldMan, Who::Woman, Who::Traveller, Who::Reader, Who::Child, Who::Stout];
    if std::env::var_os("KLANG_LINEUP").is_some() {
        return lineup
            .into_iter()
            .enumerate()
            .map(|(i, who)| (who, (i as f32 - 2.5) * 0.92, -4.3, 0.12 - 0.05 * i as f32))
            .collect();
    }
    vec![
        (Who::OldMan, -3.5, -5.0, 0.7),
        (Who::Woman, -2.3, -4.8, -0.35),
        (Who::Child, 2.35, -4.7, -0.3),
        (Who::Stout, 3.15, -5.2, -0.75),
        (Who::Traveller, -5.3, -5.9, 0.35),
        (Who::Reader, 7.4, -7.62, -0.1),
        (Who::Reader, -6.2, -7.62, 0.1),
        (Who::Woman, 9.4, -5.6, 1.9),
        (Who::Traveller, 12.5, -5.3, -0.9),
        (Who::OldMan, -11.5, -5.8, -0.5),
        (Who::Stout, -15.5, -5.2, 0.9),
    ]
}

/// People who wait.
pub fn props(props: &mut Props) {
    let dress = asked();
    for (i, (who, x, z, faces)) in places().into_iter().enumerate() {
        let (body, top, neck) = build(who, dress);
        eprintln!("FOLK {i} {} {}", body.0.order.len() / 3, top.0.order.len() / 3);
        let seed = hash(i as f32 * 9.0);
        let by = turned(vec3(x, FLOOR, z), Vec3::ONE, Vec3::Y * faces);
        let home = |code: f32| vec4(Place::Platform as i32 as f32, 0.0, code, faces);
        let thing = platform(by, Vec3::ONE).rough(0.82).seed(seed).home(home(BODY));
        props.add(TRACK, Layer::Solid, body.0, vec![thing]);
        let by = by * at(neck, Vec3::ONE);
        let thing = platform(by, Vec3::ONE).rough(0.72).seed(seed).home(home(HEAD));
        props.add(TRACK, Layer::Solid, top.0, vec![thing]);
    }
}
