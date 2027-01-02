//! `Milk` on a card of its own, drawn as an item is: `draw` called, time set by hand.

use std::fs;
use std::path::Path;
use std::thread::sleep;

use klang_milkdrop::Light;

use super::*;

const ITEM: u64 = 1;
const SIZE: [u32; 2] = [64, 64];
/// What a late frame moves on: nine of them outlast the settling.
const LATE: Duration = Duration::from_millis(100);
/// Draws until a resting picture must have settled.
const SETTLED: usize = 12;
/// Enough that looking through them outlasts a dozen draws at rest.
const MANY: usize = 20_000;

/// lactea needs more than a test's thread has without optimisation.
fn on_a_big_stack(test: fn(Milk)) {
    crate::stage::turn::wait();
    let thread = std::thread::Builder::new().stack_size(8 * 1024 * 1024);
    let run = thread.spawn(move || test(Milk::finish(Gpu::own().expect("a card")).unwrap()));
    if let Err(why) = run.unwrap().join() {
        std::panic::resume_unwind(why);
    }
}

fn presets(folder: &Path, count: usize) -> String {
    for i in 0..count {
        fs::write(folder.join(format!("{i}.milk")), format!("zoom={i}\n")).unwrap();
    }
    folder.to_string_lossy().into()
}

fn dancer(folder: &str, live: bool) -> Dancer {
    Dancer {
        told: Told {
            folder: folder.into(),
            song: "a".into(),
            live,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A draw `LATE` after the one before.
fn draw(milk: &mut Milk, dancer: &mut Dancer) -> Drawn {
    draw_item(milk, dancer, ITEM, SIZE)
}

fn draw_item(milk: &mut Milk, dancer: &mut Dancer, key: u64, size: [u32; 2]) -> Drawn {
    milk.stepped = Instant::now().checked_sub(LATE);
    milk.draw(dancer, key, size)
}

/// Draws as Qt would while the picture says it moves.
fn run_to_rest(milk: &mut Milk, dancer: &mut Dancer) -> Drawn {
    let began = Instant::now();
    loop {
        let drawn = draw(milk, dancer);
        if !drawn.moving {
            return drawn;
        }
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "moving {} wait {} status {:?}",
            drawn.moving,
            drawn.wait_ms,
            dancer.report.status
        );
        sleep(Duration::from_millis(u64::from(drawn.wait_ms.max(5))));
    }
}

fn play_until_shown(milk: &mut Milk, dancer: &mut Dancer) {
    let began = Instant::now();
    while dancer.report.status != Status::Shown {
        assert!(began.elapsed() < Duration::from_secs(30), "never shown");
        draw(milk, dancer);
        sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "needs a card"]
fn a_pause_while_the_folder_is_searched_comes_to_rest() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&presets(folder.path(), MANY), true);
        draw(&mut milk, &mut dancer);
        dancer.told.live = false;
        for _ in 0..SETTLED {
            draw(&mut milk, &mut dancer);
        }
        assert_eq!(dancer.report.status, Status::Scanning, "searched too fast");

        let drawn = run_to_rest(&mut milk, &mut dancer);
        assert_eq!(drawn.wait_ms, 0);
        assert_eq!(dancer.report.presets, MANY);
        assert_ne!(dancer.report.status, Status::Scanning);
    });
}

#[test]
#[ignore = "needs a card"]
fn next_in_a_pause_works_after_a_long_search() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&presets(folder.path(), MANY), true);
        draw(&mut milk, &mut dancer);
        dancer.told.live = false;
        dancer.wishes.push(Command::Next);
        for _ in 0..SETTLED {
            draw(&mut milk, &mut dancer);
        }
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.status, Status::Shown);
    });
}

#[test]
#[ignore = "needs a card"]
fn paused_before_the_engine_was_there_it_says_what_is() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&presets(folder.path(), 3), false);
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.presets, 3);
        assert_eq!(dancer.report.status, Status::Shown);
    });
}

#[test]
#[ignore = "needs a card"]
fn a_folder_chosen_in_a_pause_counts() {
    on_a_big_stack(|mut milk| {
        let [first, empty, other] = [(); 3].map(|()| tempfile::tempdir().unwrap());
        let mut dancer = dancer(&presets(first.path(), 3), true);
        play_until_shown(&mut milk, &mut dancer);
        dancer.told.live = false;
        run_to_rest(&mut milk, &mut dancer);
        let still = dancer.frames;

        dancer.told.folder = "/nowhere/at/all".into();
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.status, Status::NoFolder);
        assert_eq!(dancer.report.presets, 0);
        dancer.told.folder = empty.path().to_string_lossy().into();
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.status, Status::Empty);
        assert_eq!(dancer.frames, still, "the picture stands");

        dancer.told.folder = presets(other.path(), 7);
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.presets, 7);
        assert_eq!(dancer.report.status, Status::Shown);
        assert!(Path::new(&dancer.report.preset).starts_with(other.path()));
        let still = dancer.frames;
        draw(&mut milk, &mut dancer);
        assert_eq!(dancer.frames, still, "at rest again");
    });
}

#[test]
#[ignore = "needs a card"]
fn a_folder_without_presets_chosen_while_one_loads_comes_to_rest() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let good = presets(folder.path(), 3);
        let mut dancer = dancer(&good, true);
        play_until_shown(&mut milk, &mut dancer);
        // paused: next, then at once a folder that is none
        dancer.told.live = false;
        dancer.wishes.push(Command::Next);
        draw(&mut milk, &mut dancer);
        dancer.told.folder = "/nowhere/at/all".into();
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.status, Status::NoFolder);

        // playing: the same, then a pause
        dancer.told.folder = good;
        dancer.told.live = true;
        play_until_shown(&mut milk, &mut dancer);
        dancer.wishes.push(Command::Next);
        draw(&mut milk, &mut dancer);
        dancer.told.folder = empty.path().to_string_lossy().into();
        draw(&mut milk, &mut dancer);
        dancer.told.live = false;
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.status, Status::Empty);
    });
}

#[test]
#[ignore = "needs a card"]
fn a_resized_picture_stays_while_a_new_folder_shows_nothing() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&presets(folder.path(), 3), true);
        play_until_shown(&mut milk, &mut dancer);
        dancer.told.folder = empty.path().to_string_lossy().into();
        draw(&mut milk, &mut dancer);
        let drawn = draw_item(&mut milk, &mut dancer, ITEM, [80, 80]);
        assert_ne!(drawn.image, 0);
    });
}

#[test]
#[ignore = "needs a card"]
fn next_in_a_pause_changes_every_item() {
    on_a_big_stack(|mut milk| {
        const SMALL: u64 = 2;
        let folder = tempfile::tempdir().unwrap();
        let folder = presets(folder.path(), 3);
        let [mut big, mut small] = [(); 2].map(|()| dancer(&folder, true));
        play_until_shown(&mut milk, &mut big);
        draw_item(&mut milk, &mut small, SMALL, [32, 32]);
        big.told.live = false;
        small.told.live = false;
        // the change of `live` has Qt draw both once
        draw(&mut milk, &mut big);
        draw_item(&mut milk, &mut small, SMALL, [32, 32]);

        for pressed_on_big in [true, false] {
            let before = milk.pictures[&ITEM].shows;
            match pressed_on_big {
                true => big.wishes.push(Command::Next),
                false => small.wishes.push(Command::Next),
            }
            // Qt draws the one pressed, and on while it says it moves
            let began = Instant::now();
            loop {
                let drawn = match pressed_on_big {
                    true => draw(&mut milk, &mut big),
                    false => draw_item(&mut milk, &mut small, SMALL, [32, 32]),
                };
                if !drawn.moving {
                    break;
                }
                assert!(began.elapsed() < Duration::from_secs(20), "never at rest");
                sleep(Duration::from_millis(5));
            }
            let [a, b] = [ITEM, SMALL].map(|key| milk.pictures[&key].shows);
            assert_ne!(a, before, "pressed on big: {pressed_on_big}");
            assert_eq!(a, b, "pressed on big: {pressed_on_big}");
        }
    });
}

fn blending(milk: &Milk) -> bool {
    milk.painter.as_ref().expect("a show").show.blending()
}

#[test]
#[ignore = "needs a card"]
fn a_preset_loaded_in_a_pause_comes_without_a_blend() {
    on_a_big_stack(|mut milk| {
        let [first, other] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        // opened paused
        let mut dancer = dancer(&presets(first.path(), 3), false);
        run_to_rest(&mut milk, &mut dancer);
        assert_eq!(dancer.report.status, Status::Shown);
        assert!(!blending(&milk), "opened paused");

        dancer.wishes.push(Command::Next);
        run_to_rest(&mut milk, &mut dancer);
        assert!(!blending(&milk), "next");

        dancer.told.folder = presets(other.path(), 3);
        run_to_rest(&mut milk, &mut dancer);
        assert!(!blending(&milk), "another folder");

        // playing it blends
        dancer.told.live = true;
        dancer.wishes.push(Command::Next);
        let began = Instant::now();
        while !blending(&milk) {
            assert!(began.elapsed() < Duration::from_secs(30), "never blended");
            draw(&mut milk, &mut dancer);
            sleep(Duration::from_millis(5));
        }
    });
}

#[test]
#[ignore = "needs a card"]
fn a_covered_picture_does_not_come_back_in_a_pause() {
    on_a_big_stack(|mut milk| {
        const SMALL: u64 = 2;
        let folder = tempfile::tempdir().unwrap();
        let folder = presets(folder.path(), 3);
        let [mut big, mut small] = [(); 2].map(|()| dancer(&folder, true));
        play_until_shown(&mut milk, &mut big);
        draw_item(&mut milk, &mut small, SMALL, [32, 32]);
        // the big one goes behind something for long, the small one plays on
        let long = Instant::now().checked_sub(LEADS * 2).unwrap();
        milk.pictures.get_mut(&ITEM).unwrap().seen = long;
        draw_item(&mut milk, &mut small, SMALL, [32, 32]);
        let shown = milk.pictures[&SMALL].shows;

        // a folder with nothing to show: the pause draws nothing new
        let empty = tempfile::tempdir().unwrap();
        small.told.folder = empty.path().to_string_lossy().into();
        small.told.live = false;
        for _ in 0..SETTLED {
            draw_item(&mut milk, &mut small, SMALL, [32, 32]);
        }

        assert!(milk.pictures[&SMALL].shows >= shown, "an older picture");
    });
}

#[test]
#[ignore = "needs a card"]
fn items_that_come_back_in_a_pause_have_a_picture() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut first = dancer(&presets(folder.path(), 3), false);
        run_to_rest(&mut milk, &mut first);
        // all of them leave, as with the cover's square
        milk.release();

        let mut back = dancer(&folder.path().to_string_lossy(), false);
        let drawn = run_to_rest(&mut milk, &mut back);

        assert_ne!(drawn.image, 0, "an empty square");
    });
}

/// Draws nothing at all.
const BLACK: &str = "fDecay=0\nfWaveAlpha=0\nzoom=1\n";

/// Samples loud enough to count, as the player reports them.
fn music() -> String {
    let samples: Vec<String> = (0..2048)
        .map(|i| (if i % 64 < 32 { 8000 } else { -8000 }).to_string())
        .collect();
    format!("{{\"rate\":44100,\"samples\":[{}]}}", samples.join(","))
}

/// Draws in which a black preset must be gone: each moves the dance on by 0.1 s, so the
/// ordinary change comes after 300 and the skip after about 30.
const GONE_WITHIN: usize = 150;

#[test]
#[ignore = "needs a card"]
fn a_black_preset_gives_way_while_the_music_plays() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        presets(folder.path(), 1);
        fs::write(folder.path().join("black.milk"), BLACK).unwrap();
        let black = folder.path().join("black.milk");
        let mut item = dancer(&folder.path().to_string_lossy(), true);
        // first the black one, as a choice of the dance's own
        let began = Instant::now();
        while item.report.preset != black.to_string_lossy() {
            assert!(began.elapsed() < Duration::from_secs(60), "never black");
            item.samples = Some(music());
            draw(&mut milk, &mut item);
            sleep(Duration::from_millis(2));
        }
        let mut draws = 0;
        while item.report.preset == black.to_string_lossy() {
            assert!(draws < GONE_WITHIN, "stays black");
            item.samples = Some(music());
            draw(&mut milk, &mut item);
            draws += 1;
            // the looks go by the real clock
            sleep(Duration::from_millis(20));
        }
    });
}

#[test]
#[ignore = "needs a card"]
fn a_preview_in_a_pause_neither_keeps_it_moving_nor_takes_next_back() {
    on_a_big_stack(|mut milk| {
        let dir = tempfile::tempdir().unwrap();
        let folder = presets(dir.path(), 3);
        let mut chooser = dancer(&folder, true);
        play_until_shown(&mut milk, &mut chooser);
        chooser.told.live = false;
        let shown = chooser.report.preset.clone();
        let mut preview = dancer(&folder, false);
        preview.told.follow.clone_from(&shown);
        preview.told.mute = true;
        let mut both = |milk: &mut Milk, chooser: &mut Dancer| {
            let one = draw(milk, chooser).moving;
            let other = draw_item(milk, &mut preview, ITEM + 1, [32, 32]).moving;
            sleep(Duration::from_millis(5));
            one || other
        };
        let rests = (0..300).any(|_| !both(&mut milk, &mut chooser));
        assert!(rests, "never at rest");

        chooser.wishes.push(Command::Next);
        for _ in 0..100 {
            both(&mut milk, &mut chooser);
        }
        assert_ne!(chooser.report.preset, shown, "next taken back");
    });
}

#[test]
#[ignore = "needs a card"]
fn opened_paused_on_a_black_preset_it_says_so() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("black.milk"), BLACK).unwrap();
        let mut item = dancer(&folder.path().to_string_lossy(), false);
        run_to_rest(&mut milk, &mut item);
        assert!(item.report.dark, "not told");

        // a picture with something on it is not
        let other = tempfile::tempdir().unwrap();
        let lit = "fDecay=0.9\nob_size=0.2\nob_r=1\nob_a=1\n";
        fs::write(other.path().join("lit.milk"), lit).unwrap();
        item.told.folder = other.path().to_string_lossy().into();
        run_to_rest(&mut milk, &mut item);
        assert!(!item.report.dark, "lit");
    });
}

#[test]
#[ignore = "needs a card"]
fn playing_no_frame_waits_for_a_look() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut item = dancer(&presets(folder.path(), 3), true);
        play_until_shown(&mut milk, &mut item);
        for _ in 0..40 {
            let drawn = draw(&mut milk, &mut item);
            assert_eq!(drawn.wait_ms, 0, "the next frame is held up");
            sleep(Duration::from_millis(16));
        }
    });
}

mod random;

/// Textures to look through for a while, beside the presets as projectM lays them.
const TEXTURES: usize = 100_000;
/// The most a change of folder may hold the window.
const HELD: Duration = Duration::from_millis(100);

#[test]
#[ignore = "needs a card"]
fn a_change_of_folder_does_not_hold_the_window() {
    on_a_big_stack(|mut milk| {
        let root = tempfile::tempdir().unwrap();
        let [first, textures] = ["presets", "textures"].map(|n| root.path().join(n));
        fs::create_dir(&first).unwrap();
        fs::create_dir(&textures).unwrap();
        for i in 0..TEXTURES {
            fs::File::create(textures.join(format!("{i}"))).unwrap();
        }
        let other = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&presets(&first, 3), true);
        // the show is made and its textures are being looked through
        while milk.painter.is_none() {
            draw(&mut milk, &mut dancer);
            sleep(Duration::from_millis(1));
        }
        dancer.told.folder = presets(other.path(), 3);
        let began = Instant::now();
        while dancer.report.status != Status::Shown || dancer.report.presets != 3 {
            draw(&mut milk, &mut dancer);
            sleep(Duration::from_millis(1));
            assert!(began.elapsed() < Duration::from_secs(30), "never shown");
        }
        let mut longest = Duration::ZERO;
        dancer.told.folder = first.to_string_lossy().into();
        for _ in 0..200 {
            let began = Instant::now();
            draw(&mut milk, &mut dancer);
            longest = longest.max(began.elapsed());
            sleep(Duration::from_millis(1));
        }
        assert!(longest < HELD, "held {longest:?}");
    });
}

/// Drawn again and again within a second, as under a screen of 144 refreshes: the picture
/// moves on at the rate set only, and an item that copies it still gets each.
#[test]
#[ignore = "needs a card"]
fn the_picture_moves_no_more_often_than_asked_for() {
    on_a_big_stack(|mut milk| {
        const REFRESHES: u32 = 72;
        let folder = tempfile::tempdir().unwrap();
        let mut leader = dancer(&presets(folder.path(), 3), true);
        // before the show is made: another rate would make it anew while it is counted
        leader.screen = Screen {
            refresh: 144.0,
            limit: 30,
        };
        play_until_shown(&mut milk, &mut leader);
        let mut copy = dancer(&leader.told.folder, true);
        copy.told.mute = true;
        copy.screen = leader.screen;
        let small = [SIZE[0] / 2, SIZE[1] / 2];
        draw_item(&mut milk, &mut copy, ITEM + 1, small);
        let (before, copied) = (leader.frames, copy.frames);

        let began = Instant::now();
        for i in 1..=REFRESHES {
            let at = Duration::from_secs_f64(f64::from(i) / 144.0);
            sleep(at.saturating_sub(began.elapsed()));
            draw(&mut milk, &mut leader);
            draw_item(&mut milk, &mut copy, ITEM + 1, small);
        }

        // half a second at 30 a second
        let drawn = leader.frames - before;
        assert!((13..=17).contains(&drawn), "{drawn} pictures");
        let taken = copy.frames - copied;
        assert!(
            taken + 1 >= drawn && taken <= drawn + 1,
            "{taken} of {drawn}"
        );
    });
}

/// One preset, black unless it is told more than `above` as `fps`.
fn rated(folder: &Path, above: u32) -> String {
    let border = format!("per_frame_1=ob_size=if(above(fps,{above}),0.5,0);\nob_r=1\nob_a=1\n");
    fs::write(folder.join("rated.milk"), format!("{BLACK}{border}")).unwrap();
    folder.to_string_lossy().into()
}

/// What the picture of `ITEM` shows.
fn light(milk: &mut Milk) -> Light {
    let target = milk.pictures[&ITEM].target.current();
    let view = target.expect("a target").view.clone();
    let show = &mut milk.painter.as_mut().expect("a show").show;
    while show.looking() {
        show.light();
        sleep(Duration::from_millis(1));
    }

    show.look(&view);
    loop {
        if let Some(light) = show.light() {
            return light;
        }
        sleep(Duration::from_millis(1));
    }
}

/// Draws a few pictures at any rate, a new show's included.
fn draw_on(milk: &mut Milk, dancer: &mut Dancer) {
    for _ in 0..5 {
        sleep(Duration::from_millis(40));
        draw(milk, dancer);
    }
    play_until_shown(milk, dancer);
    sleep(Duration::from_millis(40));
    draw(milk, dancer);
}

#[test]
#[ignore = "needs a card"]
fn a_preset_is_told_the_rate_set() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&rated(folder.path(), 45), true);
        for (limit, want) in [(30, Light::Dark), (60, Light::Lit), (30, Light::Dark)] {
            dancer.screen = Screen {
                refresh: 144.0,
                limit,
            };
            draw_on(&mut milk, &mut dancer);
            assert_eq!(light(&mut milk), want, "{limit} a second");
        }
    });
}

#[test]
#[ignore = "needs a card"]
fn a_preset_is_told_of_a_faster_screen() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&rated(folder.path(), 100), true);
        for (refresh, want) in [(60.0, Light::Dark), (144.0, Light::Lit)] {
            dancer.screen = Screen { refresh, limit: 0 };
            draw_on(&mut milk, &mut dancer);
            assert_eq!(light(&mut milk), want, "on {refresh}");
        }
    });
}

/// A screen's rate as told wobbles; that must not begin the picture anew.
#[test]
#[ignore = "needs a card"]
fn a_wobble_of_the_screen_keeps_the_show() {
    on_a_big_stack(|mut milk| {
        let folder = tempfile::tempdir().unwrap();
        let mut dancer = dancer(&presets(folder.path(), 3), true);
        for refresh in [59.4, 59.6, 59.4] {
            dancer.screen = Screen { refresh, limit: 0 };
            draw_on(&mut milk, &mut dancer);
            assert_eq!(milk.painter.as_ref().map(|p| p.fps), Some(59), "{refresh}");
        }
    });
}

#[test]
#[ignore = "needs a card"]
fn another_rate_in_a_pause_keeps_the_preset() {
    on_a_big_stack(|mut milk| {
        let kept = tempfile::tempdir().unwrap();
        let folder = rated(kept.path(), 45);
        let screen = |limit| Screen {
            refresh: 144.0,
            limit,
        };
        let mut first = dancer(&folder, true);
        first.screen = screen(60);
        draw_on(&mut milk, &mut first);
        first.told.live = false;
        run_to_rest(&mut milk, &mut first);
        // all of them leave, as with the cover's square
        milk.release();

        let mut back = dancer(&folder, false);
        back.screen = screen(30);
        run_to_rest(&mut milk, &mut back);
        assert_eq!(back.report.status, Status::Shown);
        assert_eq!(light(&mut milk), Light::Lit, "the paused picture");

        // the new rate counts once it plays
        back.told.live = true;
        draw_on(&mut milk, &mut back);
        assert_eq!(light(&mut milk), Light::Dark);
    });
}
