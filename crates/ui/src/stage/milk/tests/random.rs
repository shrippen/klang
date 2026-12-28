//! Any order of what can happen to one window's items, then a pause: they rest, say what the
//! folder is and show one picture of it.

use super::*;

/// Sequences of the suite; `KLANG_FUZZ` sets another number.
const SEQUENCES: u64 = 12;
const OPERATIONS: usize = 25;
const SIZES: [[u32; 2]; 3] = [[32, 32], [64, 64], [96, 64]];

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % end as u64) as usize
    }
}

fn collection(good: usize, broken: usize) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    presets(folder.path(), good);
    for i in 0..broken {
        let text = format!("zoom={i}\n\0");
        fs::write(folder.path().join(format!("broken{i}.milk")), text).unwrap();
    }
    folder
}

struct Item {
    dancer: Dancer,
    size: [u32; 2],
    there: bool,
}

/// Every item there draws once; whether one says it moves, and the longest wait asked.
fn round(milk: &mut Milk, items: &mut [Item; 2]) -> (bool, u32) {
    let mut moving = false;
    let mut wait = 0;
    for (key, item) in items.iter_mut().enumerate() {
        if !item.there {
            continue;
        }
        let drawn = draw_item(milk, &mut item.dancer, key as u64 + 1, item.size);
        moving |= drawn.moving;
        wait = wait.max(drawn.wait_ms);
    }
    (moving, wait)
}

#[test]
#[ignore = "needs a card"]
fn after_anything_the_items_rest_with_one_picture() {
    on_a_big_stack(|mut milk| {
        let folders = [(4, 0), (0, 0), (0, 12), (3, 3), (500, 0)];
        let folders = folders.map(|(good, broken)| collection(good, broken));
        let mut names: Vec<String> = folders
            .iter()
            .map(|f| f.path().to_string_lossy().into())
            .collect();
        names.push("/nowhere/at/all".into());
        let expected = [
            Status::Shown,
            Status::Empty,
            Status::Failed,
            Status::Shown,
            Status::Shown,
            Status::NoFolder,
        ];

        let sequences = std::env::var("KLANG_FUZZ")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(SEQUENCES);
        for seed in 0..sequences {
            sequence(&mut milk, seed, &names, &expected);
        }
    });
}

/// One thing that can happen; `pressed` is the item whose button it is.
fn happen(
    milk: &mut Milk,
    rng: &mut Rng,
    items: &mut [Item; 2],
    names: &[String],
    operation: usize,
    at: &mut usize,
    pressed: usize,
) {
    match operation {
        0 => items
            .iter_mut()
            .for_each(|i| i.dancer.told.live = !i.dancer.told.live),
        1 => {
            *at = rng.below(names.len());
            items
                .iter_mut()
                .for_each(|i| i.dancer.told.folder.clone_from(&names[*at]));
        }
        2 => {
            let song = rng.below(3).to_string();
            items
                .iter_mut()
                .for_each(|i| i.dancer.told.song.clone_from(&song));
        }
        3 => items[pressed].dancer.wishes.push(Command::Next),
        4 => items[pressed].dancer.wishes.push(Command::Previous),
        5 => items
            .iter_mut()
            .for_each(|i| i.dancer.told.held = !i.dancer.told.held),
        6 => items[pressed].size = SIZES[rng.below(SIZES.len())],
        7 => {
            items[1].there = !items[1].there;
            if !items[1].there {
                milk.forget_item(2);
            }
        }
        _ => {}
    }
}

/// Paused, as Qt draws them: until none says it moves.
fn settle(milk: &mut Milk, items: &mut [Item; 2], told: &str) {
    items.iter_mut().for_each(|i| i.dancer.told.live = false);
    let began = Instant::now();
    loop {
        let (moving, wait) = round(milk, items);
        if !moving {
            assert_eq!(wait, 0, "{told}");
            break;
        }
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{told}: never at rest, wait {wait} {:?}",
            items[0].dancer.report.status
        );
        sleep(Duration::from_millis(u64::from(wait.max(2))));
    }
}

fn sequence(milk: &mut Milk, seed: u64, names: &[String], expected: &[Status]) {
    let rng = &mut Rng(seed);
    let mut at = 0;
    let live = rng.below(2) == 0;
    let mut items = [true, false].map(|there| Item {
        dancer: dancer(&names[0], live),
        size: SIZES[usize::from(there)],
        there,
    });
    let mut done = Vec::new();
    for _ in 0..OPERATIONS {
        let operation = rng.below(10);
        let pressed = usize::from(items[1].there && rng.below(2) == 0);
        happen(milk, rng, &mut items, names, operation, &mut at, pressed);
        done.push((operation, at, pressed));
        for _ in 0..rng.below(6) {
            round(milk, &mut items);
            sleep(Duration::from_millis(rng.below(4) as u64));
        }
    }

    settle(milk, &mut items, &format!("seed {seed}: {done:?}"));

    let there = |i: &&Item| i.there;
    for item in items.iter().filter(there) {
        let report = &item.dancer.report;
        assert_eq!(report.status, expected[at], "seed {seed}: {at} {done:?}");
        if report.status == Status::Shown {
            let shelf = Path::new(&names[at]);
            assert!(
                Path::new(&report.preset).starts_with(shelf),
                "seed {seed}: {} not of {shelf:?} {done:?}",
                report.preset
            );
        }
    }
    if let Some(path) = milk.dance.path() {
        assert!(path.starts_with(&names[at]), "seed {seed}: {path:?}");
    }
    if items[1].there {
        let [a, b] = [1, 2].map(|key| milk.pictures.get(&key).map(|p| p.shows));
        assert_eq!(a, b, "seed {seed}: two pictures {done:?}");
    }
}
