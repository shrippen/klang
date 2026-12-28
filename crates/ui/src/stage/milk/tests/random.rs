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
    /// Behind something: Qt does not draw it.
    covered: bool,
    /// Qt draws it in the next round: it moves, changed or was woken.
    due: bool,
    /// Its last draw left a picture to show.
    pictured: bool,
}

/// Qt draws the items that are due, and only those.
fn round(milk: &mut Milk, items: &mut [Item; 2]) -> (bool, u32) {
    let mut moving = false;
    let mut wait = 0;
    for index in 0..items.len() {
        let item = &mut items[index];
        if !item.there || item.covered || !item.due {
            continue;
        }
        let key = index as u64 + 1;
        let held = seen(milk, items);
        let item = &mut items[index];
        let drawn = draw_item(milk, &mut item.dancer, key, item.size);
        // in a pause no picture in sight goes back to an older one
        let paused = !item.dancer.told.live;
        let now = seen(milk, items);
        let older = held.iter().zip(&now).any(|(before, after)| after < before);
        assert!(
            !(paused && older),
            "an older picture: {held:?} then {now:?}"
        );
        let item = &mut items[index];
        item.due = drawn.moving || drawn.wait_ms > 0;
        item.pictured = drawn.image != 0;
        moving |= item.due;
        wait = wait.max(drawn.wait_ms);
        if drawn.wake {
            items[1 - index].due = true;
            moving = true;
        }
    }
    (moving, wait)
}

/// The number of the picture each item in sight holds; 0 for the others.
fn seen(milk: &Milk, items: &[Item; 2]) -> [u64; 2] {
    [0, 1].map(|index| {
        let in_sight = items[index].there && !items[index].covered;
        let picture = milk.pictures.get(&(index as u64 + 1));
        picture.filter(|_| in_sight).map_or(0, |p| p.shows)
    })
}

/// The number of the newest picture any item holds.
fn newest(milk: &Milk) -> u64 {
    milk.pictures.values().map(|p| p.shows).max().unwrap_or(0)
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
        0 => items.iter_mut().for_each(|i| {
            i.dancer.told.live = !i.dancer.told.live;
            i.due = true;
        }),
        1 => {
            *at = rng.below(names.len());
            items.iter_mut().for_each(|i| {
                i.dancer.told.folder.clone_from(&names[*at]);
                i.due = true;
            });
        }
        2 => {
            let song = rng.below(3).to_string();
            items.iter_mut().for_each(|i| {
                i.dancer.told.song.clone_from(&song);
                i.due = true;
            });
        }
        3 | 4 => {
            let wish = [Command::Next, Command::Previous][operation - 3];
            items[pressed].dancer.wishes.push(wish);
            items[pressed].due = true;
        }
        5 => items.iter_mut().for_each(|i| {
            i.dancer.told.held = !i.dancer.told.held;
            i.due = true;
        }),
        6 => {
            items[pressed].size = SIZES[rng.below(SIZES.len())];
            items[pressed].due = true;
        }
        7 => {
            items[1].there = !items[1].there;
            items[1].due = true;
            items[1].pictured = false;
            if !items[1].there {
                milk.forget_item(2);
            }
        }
        // behind something for long, or out again
        8 => {
            items[0].covered = !items[0].covered;
            items[0].due = true;
            if let Some(picture) = milk.pictures.get_mut(&1).filter(|_| items[0].covered) {
                picture.seen = Instant::now().checked_sub(LEADS * 2).unwrap();
            }
        }
        _ => {}
    }
}

/// Paused, as Qt draws them: until none is due.
fn settle(milk: &mut Milk, items: &mut [Item; 2], told: &str) {
    items.iter_mut().for_each(|i| {
        i.due |= i.dancer.told.live;
        i.dancer.told.live = false;
    });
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
        covered: false,
        due: true,
        pictured: false,
    });
    let mut done = Vec::new();
    for _ in 0..OPERATIONS {
        let operation = rng.below(11);
        // a covered item's buttons cannot be pressed
        let pressed = usize::from(items[1].there && (items[0].covered || rng.below(2) == 0));
        happen(milk, rng, &mut items, names, operation, &mut at, pressed);
        done.push((operation, at, pressed));
        for _ in 0..rng.below(6) {
            round(milk, &mut items);
            sleep(Duration::from_millis(rng.below(4) as u64));
        }
    }

    // with one item behind something and no other, nothing is drawn at all
    if items[0].covered && !items[1].there {
        items[0].covered = false;
        items[0].due = true;
    }
    let shown = newest(milk);
    settle(milk, &mut items, &format!("seed {seed}: {done:?}"));

    let seen: Vec<usize> = (0..2)
        .filter(|&i| items[i].there && !items[i].covered)
        .collect();
    for &i in &seen {
        let item = &items[i];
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
    for &i in &seen {
        let shows = milk.pictures.get(&(i as u64 + 1)).map_or(0, |p| p.shows);
        assert!(shows >= shown, "seed {seed}: {i} older picture {done:?}");
        assert!(
            expected[at] != Status::Shown || items[i].pictured,
            "seed {seed}: {i} stays empty {done:?}"
        );
    }
    if let [a, b] = seen[..] {
        let [first, second] = [a, b].map(|i| &items[i].dancer.report);
        assert_eq!(first.preset, second.preset, "seed {seed}: {done:?}");
        let [x, y] = [1, 2].map(|key| milk.pictures.get(&key).map(|p| p.shows));
        assert_eq!(x, y, "seed {seed}: two pictures {done:?}");
    }
}
