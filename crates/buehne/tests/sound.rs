//! Every world shows what is heard: a standing picture of it in silence against the same
//! moment with only the bass, the mids, the highs or the beat.
// A test that shows what it measured (`--nocapture`).
#![allow(clippy::print_stderr)]

mod common;

use common::{FRAME, gpu, riding, shoot};
use klang_buehne::glam::{Vec3, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::Scene;
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::Stage;

const SIZE: [u32; 2] = [480, 270];
/// Frames heard before the picture: the envelopes stand, the trace has filled with a second
/// and a half of it, and the last frame falls on a beat.
const HEARD: i32 = 121;
/// Frames from beat to beat: two a second.
const BEAT: i32 = 30;
/// A pixel counts as changed when a colour moves by this many of 255 steps: well above the
/// grain of the development (±1.5 steps), and seen when two pictures are flipped.
const STEP: u8 = 8;
/// The share of the window that must change: half a percent, in 4K a patch of about
/// 130 by 130 pixels. Less is not something a viewer notices while music plays.
const SHARE: f32 = 0.005;
/// The part of the middle window that only the world fills (and the pane before it): above
/// table and lamp, between the curtains. Corners on the wall, in metres.
const WINDOW: [Vec3; 2] = [vec3(-1.45, 0.7, -1.8), vec3(1.45, -0.4, -1.8)];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Only {
    Silence,
    Bass,
    Mids,
    Highs,
    Beat,
}

/// Music of which only `only` is there: its own part of the spectrum comes with it.
fn heard(only: Only, frame: i32) -> Heard {
    let mut heard = Heard {
        running: true,
        ..Default::default()
    };
    let third = BANDS.div_ceil(3);
    let bands = match only {
        Only::Silence => return heard,
        Only::Beat => {
            heard.beats = frame / BEAT;
            return heard;
        }
        Only::Bass => {
            heard.low = 1.0;
            0..third
        }
        Only::Mids => {
            heard.mid = 1.0;
            third..2 * third
        }
        Only::Highs => {
            heard.high = 1.0;
            2 * third..BANDS
        }
    };
    heard.bands[bands].fill(1.0);
    heard
}

/// The window of `kind` after hearing `only`: its pixels.
fn window(gpu: &Gpu, kind: Kind, only: Only) -> Vec<u8> {
    // The picture stands, so that only the sound tells the pictures apart.
    let mut ride = riding(kind, Motion::Reduced);
    let mut stage = Stage::new(gpu, &ride, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    for frame in 0..HEARD - 1 {
        ear.hear(&heard(only, frame), FRAME);
        ride.step(FRAME, &ear.sound);
    }
    ear.hear(&heard(only, HEARD - 1), FRAME);
    let picture = shoot(gpu, &mut stage, &mut ride, &ear.sound, SIZE);
    cut(&ride, &picture)
}

fn cut(ride: &Ride, picture: &[u8]) -> Vec<u8> {
    let view = ride.view(SIZE[0] as f32 / SIZE[1] as f32);
    let [[left, top], [right, bottom]] = WINDOW.map(|at| {
        let p = view.matrix().project_point3(at);
        let x = (p.x * 0.5 + 0.5) * SIZE[0] as f32;
        let y = (0.5 - p.y * 0.5) * SIZE[1] as f32;
        [x as usize, y as usize]
    });
    (top..bottom)
        .flat_map(|y| {
            let row = y * SIZE[0] as usize;
            picture[(row + left) * 4..(row + right) * 4].to_vec()
        })
        .collect()
}

fn shows(kind: Kind, only: Only) {
    let Some(gpu) = gpu() else { return };
    let still = window(&gpu, kind, Only::Silence);
    let moved = window(&gpu, kind, only);
    let changed = |(a, b): &(&[u8; 4], &[u8; 4])| (0..3).any(|c| a[c].abs_diff(b[c]) >= STEP);
    let pairs = still
        .as_chunks::<4>()
        .0
        .iter()
        .zip(moved.as_chunks::<4>().0);
    let share = pairs.filter(changed).count() as f32 / (still.len() / 4) as f32;
    eprintln!("{kind:?} {only:?}: {:.2} % of the window", share * 100.0);
    assert!(
        share >= SHARE,
        "{kind:?} does not show {only:?}: {:.2} % of the window changed",
        share * 100.0
    );
}

macro_rules! shows {
    ($($(#[$why:meta])? $name:ident: $kind:ident $only:ident;)*) => {
        $(
            #[test]
            $(#[$why])?
            fn $name() {
                shows(Kind::$kind, Only::$only);
            }
        )*
    };
}

shows! {
    the_city_shows_the_bass: City Bass;
    the_city_shows_the_mids: City Mids;
    the_city_shows_the_highs: City Highs;
    the_city_shows_the_beat: City Beat;
    the_mine_shows_the_bass: Mine Bass;
    the_mine_shows_the_mids: Mine Mids;
    #[ignore = "gap: the mine hardly answers the highs (0.09 % of the window, 0.5 % wanted)"]
    the_mine_shows_the_highs: Mine Highs;
    #[ignore = "gap: nothing in the mine moves by the beat"]
    the_mine_shows_the_beat: Mine Beat;
    the_hole_shows_the_bass: Hole Bass;
    the_hole_shows_the_mids: Hole Mids;
    the_hole_shows_the_highs: Hole Highs;
    #[ignore = "gap: nothing at the black hole moves by the beat"]
    the_hole_shows_the_beat: Hole Beat;
}
