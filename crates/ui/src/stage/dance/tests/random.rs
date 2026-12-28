//! Any order of what can happen, then a pause: the picture rests, says what the folder is
//! and chose nothing outside it. The picture is stood in for: a preset asked for comes some
//! frames later, and, as `Milk` does it, only while the folder it was asked from is told.

use super::*;

/// Sequences of the suite; `KLANG_FUZZ` sets another number.
const SEQUENCES: u64 = 300;
const OPERATIONS: usize = 40;
/// Frames a paused picture may take to rest: five seconds.
const PATIENCE: usize = 300;

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn below(&mut self, end: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % end
    }
}

/// A folder of `good` presets and `broken` ones (they end in a 0 byte).
fn collection(good: usize, broken: usize) -> tempfile::TempDir {
    let folder = folder(good);
    for i in 0..broken {
        let text = format!("zoom={i}\n\0");
        fs::write(folder.path().join(format!("broken{i}.milk")), text).unwrap();
    }
    folder
}

struct Picture {
    state: State,
    /// Of the last load, and frames until it is there.
    asked: PathBuf,
    folder: String,
    frames: u64,
}

impl Picture {
    fn collect(&mut self, told: &str) {
        if self.state != State::Loading || self.folder != told {
            return;
        }
        if self.frames > 0 {
            self.frames -= 1;
            return;
        }
        let text = fs::read(&self.asked).unwrap_or_default();
        self.state = match text.last() {
            Some(0) | None => State::Failed(self.asked.clone()),
            _ => State::Shown,
        };
    }
}

struct World {
    dance: Dance,
    told: Told,
    picture: Picture,
}

impl World {
    /// One frame as `Milk` draws it.
    fn frame(&mut self, rng: &mut Rng) {
        self.dance.tell(&self.told);
        let load = self.dance.step(FRAME, &self.picture.state);
        if let Some(path) = load {
            let shelf = Path::new(&self.told.folder);
            assert!(path.starts_with(shelf), "{path:?} is not of {shelf:?}");
            self.picture = Picture {
                state: State::Loading,
                asked: path,
                folder: self.told.folder.clone(),
                frames: rng.below(20),
            };
        }
        if self.dance.awake() {
            self.picture.collect(&self.told.folder);
        }
        if self.dance.scanning() {
            std::thread::sleep(Duration::from_micros(200));
        }
    }
}

/// Folders of every kind, and what each is said to be.
fn folders() -> (Vec<tempfile::TempDir>, Vec<String>, [Status; 7]) {
    let kept: Vec<_> = [(4, 0), (0, 0), (0, 12), (3, 3), (200, 0), (1, 0)]
        .into_iter()
        .map(|(good, broken)| collection(good, broken))
        .collect();
    let mut names: Vec<String> = kept
        .iter()
        .map(|f| f.path().to_string_lossy().into())
        .collect();
    names.push("/nowhere/at/all".into());
    let said = [
        Status::Shown,
        Status::Empty,
        Status::Failed,
        Status::Shown,
        Status::Shown,
        Status::Shown,
        Status::NoFolder,
    ];
    (kept, names, said)
}

#[test]
fn after_anything_a_pause_comes_to_rest() {
    let (_kept, names, expected) = folders();
    let sequences = std::env::var("KLANG_FUZZ")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(SEQUENCES);
    for seed in 0..sequences {
        let rng = &mut Rng(seed);
        let mut at = 0;
        let mut world = World {
            dance: Dance::new(seed),
            told: Told {
                folder: names[at].clone(),
                live: rng.below(2) == 0,
                ..Default::default()
            },
            picture: Picture {
                state: State::Empty,
                asked: PathBuf::new(),
                folder: String::new(),
                frames: 0,
            },
        };
        let mut done = Vec::new();
        for _ in 0..OPERATIONS {
            let operation = rng.below(8);
            match operation {
                0 => world.told.live = !world.told.live,
                1 => {
                    at = rng.below(names.len() as u64) as usize;
                    world.told.folder = names[at].clone();
                }
                2 => world.told.song = rng.below(3).to_string(),
                3 => world.dance.wish(Command::Next),
                4 => world.dance.wish(Command::Previous),
                5 => world.told.held = !world.told.held,
                _ => {}
            }
            done.push((operation, at));
            for _ in 0..rng.below(30) {
                world.frame(rng);
            }
        }

        world.told.live = false;
        let mut frames = 0;
        loop {
            world.frame(rng);
            if !world.dance.awake() && !world.dance.scanning() {
                break;
            }
            // looking through the folder is not the picture moving
            frames += usize::from(!world.dance.scanning());
            assert!(
                frames < PATIENCE,
                "seed {seed}: never at rest, {:?} {done:?}",
                world.picture.state
            );
        }
        let status = world.dance.status(&world.picture.state);
        assert_eq!(status, expected[at], "seed {seed}: folder {at} {done:?}");
        if let Some(path) = world.dance.path() {
            assert!(path.starts_with(&names[at]), "seed {seed}: {path:?}");
        }
    }
}
