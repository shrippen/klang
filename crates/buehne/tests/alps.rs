//! The ride through the alps, kilometres from where it began.

mod common;

use common::gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::alps::Alps;
use klang_buehne::route::{Course, End, plan};
use klang_buehne::scene::Scene;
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

/// Surfaces are first laid down in depth alone and then painted. Both have to place a
/// corner the same, far out too, or the table's things show black holes.
#[test]
fn far_out_nothing_aboard_is_left_black() {
    let Some(gpu) = gpu() else { return };
    let course = Course {
        loud: vec![0.6; SECONDS as usize * 10],
        bars: (0..SECONDS / 2).map(|i| f64::from(i * 2)).collect(),
        energy: 0.8,
    };
    let mut alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    let mut ear = Ear::default();
    let mut stage = Stage::new(&gpu, &alps, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));

    let mut seen = Vec::new();
    for t in FAR {
        alps.seek(t);
        ear.hear(&Default::default(), 1.0);
        let setting = alps.step(0.0, &ear.sound);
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
