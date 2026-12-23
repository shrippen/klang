//! The table of `examples/touch.rs`, played through without a window: what the script's hand
//! does is checked where things stand and in the picture.

mod common;
#[path = "../examples/touch/play.rs"]
mod play;
// The pictures' names are for the example.
#[allow(dead_code)]
#[path = "../examples/touch/table.rs"]
mod table;

use common::gpu;
use klang_buehne::glam::{Vec3, vec3};
use klang_buehne::quality::Quality;
use play::Play;
use table::{Kind, view};

const SIZE: [u32; 2] = [320, 180];
const DIE: usize = 5;
const RECORD: usize = 3;
const DOLL: usize = 7;

/// The mean colour of 3 by 3 pixels where `at` is seen.
fn seen(picture: &[u8], at: Vec3) -> Vec3 {
    let p = view(16.0 / 9.0).matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as i32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as i32;
    let mut sum = Vec3::ZERO;
    for (dx, dy) in (-1..2).flat_map(|x| (-1..2).map(move |y| (x, y))) {
        let i = ((y + dy) * SIZE[0] as i32 + x + dx) as usize * 4;
        sum += vec3(
            picture[i].into(),
            picture[i + 1].into(),
            picture[i + 2].into(),
        );
    }
    sum / 9.0
}

#[test]
fn a_thing_under_the_pointer_is_taken_dragged_and_let_fall() {
    let mut play = Play::new();
    let was = play.table.things[DIE].at;
    play.until(0.7);
    assert_eq!(play.table.touched(), Some(DIE), "over the die");
    assert_eq!(play.table.holding(), None);

    play.until(1.65);
    assert_eq!(play.table.holding(), Some(DIE));
    let dragged = play.table.things[DIE].at;
    assert!(dragged.y > was.y + 0.12, "not lifted: {dragged}");
    assert!(dragged.distance(was) > 0.2, "not dragged: {dragged}");

    play.until(2.5);
    let laid = play.table.things[DIE].at;
    assert_eq!(laid.y, play.table.things[DIE].rest, "still in the air");
    assert!((laid - dragged).truncate().x.abs() < 0.05, "{laid}");
}

#[test]
fn the_figure_and_a_record_follow_the_hand() {
    let mut play = Play::new();
    for (time, thing) in [(3.6, DOLL), (6.0, RECORD)] {
        let was = play.table.things[thing].at;
        play.until(time);
        assert_eq!(play.table.holding(), Some(thing), "at {time}");
        let now = play.table.things[thing].at;
        assert!(now.distance(was) > 0.2, "{thing} stayed: {now}");
    }
    play.until(7.5);
    assert!(play.table.holding().is_none());
    for thing in &play.table.things {
        assert_eq!(thing.at.y, thing.rest);
        assert!(!matches!(thing.kind, Kind::Doll) || thing.rest == 0.0);
    }
}

#[test]
fn the_picture_shows_where_the_die_went() {
    let Some(gpu) = gpu() else { return };
    let mut play = Play::new();
    let mut stage = play.stage(&gpu, Quality::MIDDLE);
    let setting = play.until(0.1);
    let before = play.picture(&gpu, &mut stage, &setting, SIZE);
    let was = play.table.things[DIE].at;
    let setting = play.until(2.5);
    let after = play.picture(&gpu, &mut stage, &setting, SIZE);
    let now = play.table.things[DIE].at;
    // The top of the die, beside its middle pip.
    let top = vec3(0.022, 0.04, 0.0);
    let (ivory, wood) = (seen(&before, was + top), seen(&after, was + top));
    assert!(ivory.z > wood.z + 40.0, "{ivory} {wood}");
    let gone = seen(&before, now + top);
    let come = seen(&after, now + top);
    assert!(come.z > gone.z + 40.0, "{gone} {come}");
}
