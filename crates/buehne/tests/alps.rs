//! The ride through the alps, kilometres from where it began.

mod common;

use std::thread;
use std::time::Duration;

use common::gpu;
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::alps::Alps;
use klang_buehne::route::{Course, End, plan};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const SIZE: [u32; 2] = [960, 540];
/// A song of seven minutes, as ten values of loudness a second.
const SECONDS: u32 = 420;
/// Seconds into it: kilometres along the way. A hole shows only where the rounding falls
/// so, hence several places.
const FAR: [f32; 6] = [250.0, 290.0, 320.0, 350.0, 380.0, 410.0];
/// Deep creases are black at any distance, some 60 pixels of this size; the holes that
/// rounding tore were up to 400.
const DARK: usize = 100;
/// How much brighter than the ride the table is developed to be looked at.
const LIFT: f32 = 4.0;

/// The ride of a seven-minute song and a stage for it.
fn aboard(gpu: &Gpu) -> (Alps, Stage) {
    let course = Course {
        loud: vec![0.6; SECONDS as usize * 10],
        bars: (0..SECONDS / 2).map(|i| f64::from(i * 2)).collect(),
        energy: 0.8,
    };
    let alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    let stage = Stage::new(gpu, &alps, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    (alps, stage)
}

/// Surfaces are first laid down in depth alone and then painted. Both have to place a
/// corner the same, far out too, or the table's things show black holes.
#[test]
fn far_out_nothing_aboard_is_left_black() {
    let Some(gpu) = gpu() else { return };
    let (mut alps, mut stage) = aboard(&gpu);
    let mut ear = Ear::default();

    let mut seen = Vec::new();
    for t in FAR {
        alps.seek(t);
        ear.hear(&Default::default(), 1.0);
        let mut setting = alps.step(0.0, &ear.sound);
        // Brighter: the curve takes dim wood down to black, a hole stays black anyway.
        setting.exposure *= LIFT;
        let view = alps.view(SIZE[0] as f32 / SIZE[1] as f32);
        let now = Now {
            props: alps.props(),
            setting: &setting,
            sound: &ear.sound,
            time: t,
        };
        let picture = still(&gpu, &mut stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0);

        // The table and what stands on it: the lowest fifth.
        let table = &picture[(SIZE[0] * SIZE[1] * 4 / 5 * 4) as usize..];
        seen.push(table.chunks(4).filter(|p| p[..3] == [0, 0, 0]).count());
    }
    assert!(
        seen.iter().all(|&black| black <= DARK),
        "black pixels on the table: {seen:?}"
    );
}

/// Metres the train drives from one picture of a film to the next, and how many such.
const STEP: f32 = 0.4;
const STEPS: u32 = 60;
/// A change of one channel that the eye sees.
const SEEN: u8 = 24;
/// Pixels that may change with one step: the soft rims that glide along.
const STIRRED: usize = 150;
/// Seconds into the song.
const PLACES: [f32; 10] = [
    30.0, 60.0, 90.0, 120.0, 150.0, 180.0, 210.0, 240.0, 300.0, 360.0,
];

/// The sun's shadow map drives with the train. Its rim must not be seen doing so: tree
/// shadows it cuts off and lets back flicker.
#[test]
fn shadows_do_not_come_and_go_with_the_train() {
    let Some(gpu) = gpu() else { return };
    let (mut alps, mut stage) = aboard(&gpu);
    let mut ear = Ear::default();

    let mut worst = Vec::new();
    for t in PLACES {
        ear.hear(&Default::default(), 1.0);
        alps.seek(t + 1.0);
        let ahead = alps.step(0.0, &ear.sound).sun.about;
        alps.seek(t);
        let mut setting = alps.step(0.0, &ear.sound);
        let (from, way) = (setting.sun.about, (ahead - setting.sun.about).normalize());
        // Only land and plants: the compartment rides in the middle of the map, always.
        setting.hidden = !0;

        let view = alps.view(SIZE[0] as f32 / SIZE[1] as f32);
        let mut shot = |setting: &Setting| {
            let now = Now {
                props: alps.props(),
                setting,
                sound: &ear.sound,
                time: t,
            };
            // The land and its plants come from other threads: draw until all are there.
            loop {
                let picture = still(&gpu, &mut stage, &[view], SIZE, &now)
                    .expect("a picture")
                    .remove(0);
                if alps.land().is_some_and(|land| land.complete()) {
                    break picture;
                }
                thread::sleep(Duration::from_millis(3));
            }
        };
        // Once more: the first complete frame may still have drawn without the last tiles.
        shot(&setting);
        let mut before = shot(&setting);

        let mut most = 0;
        for i in 1..=STEPS {
            setting.sun.about = from + way * (STEP * i as f32);
            let after = shot(&setting);
            let pixels = before.chunks(4).zip(after.chunks(4));
            let changed = pixels
                .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > SEEN))
                .count();
            most = most.max(changed);
            before = after;
        }
        worst.push(most);
    }
    assert!(
        worst.iter().all(|&n| n <= STIRRED),
        "most pixels that change with one step: {worst:?}"
    );
}
