//! `Milk` on a card of its own, drawn as an item is: `draw` called, time set by hand.

use std::fs;
use std::path::Path;
use std::thread::sleep;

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
    milk.stepped = Instant::now().checked_sub(LATE);
    milk.draw(dancer, ITEM, SIZE)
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
