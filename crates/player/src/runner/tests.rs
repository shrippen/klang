//! The runner on the demo library and the silent device, stepped by hand.

use std::path::Path;
use std::time::{Duration, Instant};

use klang_engine::Loss;

use super::*;

const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(10);

fn runner(dir: &Path) -> Runner {
    let silent = klang_engine::devices().iter().any(|d| d.id == SILENT);
    assert!(silent, "no {SILENT} device: the test would be heard");
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    let world = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
    let parts = Parts {
        engine: Engine::start(settings.engine()).expect("the silent device"),
        library: Library::demo(Path::new(world), dir).unwrap(),
        haptik: Default::default(),
        settings: SettingsCell::new(settings),
        cache: dir.to_path_buf(),
    };
    let (_commands, commands) = crossbeam_channel::unbounded();
    let (events, _told) = crossbeam_channel::unbounded();
    let (levels, _heard) = crossbeam_channel::bounded(1);
    let wires = Wires {
        commands,
        events,
        levels,
        status: Default::default(),
    };
    Runner::new(parts, wires)
}

fn until_open(runner: &mut Runner, what: &str) {
    let start = Instant::now();
    while !runner.core.output_back() {
        assert!(start.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(20));
        runner.tick();
    }
}

#[test]
fn the_core_is_told_when_an_output_opens_after_a_loss() {
    let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, Into::into);
    let dir = base.join(format!("klang-runner-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut runner = runner(&dir);
    until_open(&mut runner, "the first output");

    runner.engine(EngineEvent::DeviceLost {
        why: "gone".into(),
        cause: Loss::Gone,
    });
    assert!(!runner.core.output_back());
    until_open(&mut runner, "the output opened anew");
    let _ = std::fs::remove_dir_all(dir);
}
