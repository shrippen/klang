//! The runner on the demo library and the silent device, stepped by hand.

use std::path::Path;
use std::time::{Duration, Instant};

use klang_engine::{Loss, Opened};

use super::*;

const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(10);

fn runner(dir: &Path) -> Runner {
    runner_told(dir).0
}

fn runner_told(dir: &Path) -> (Runner, Receiver<Event>) {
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
        taps: super::Taps::new(super::heed::made_up()),
        cache: dir.to_path_buf(),
    };
    let (_commands, commands) = crossbeam_channel::unbounded();
    let (events, told) = crossbeam_channel::unbounded();
    let (levels, _heard) = crossbeam_channel::bounded(1);
    let wires = Wires {
        commands,
        events,
        levels,
        status: Default::default(),
    };
    (Runner::new(parts, wires), told)
}

/// One looping tone, written for the test.
fn tone(dir: &Path) -> klang_engine::Scene {
    let path = dir.join("tone.wav");
    let samples: Vec<i16> = (0..48_000)
        .map(|n| (3000.0 * (n as f32 * 0.13).sin()) as i16)
        .collect();
    let bytes = samples.len() as u32 * 2;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(48_000u32.to_le_bytes());
    wav.extend(96_000u32.to_le_bytes());
    wav.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.extend(samples.iter().flat_map(|v| v.to_le_bytes()));
    std::fs::write(&path, wav).unwrap();
    let track = klang_engine::Track {
        id: "tone".into(),
        path,
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    klang_engine::Scene {
        sources: vec![klang_engine::Source {
            ending: klang_engine::Ending::Loop,
            ..klang_engine::Source::new("tone", track)
        }],
        glide_s: 0.0,
        hurry: None,
    }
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
    let dir = tempfile::tempdir().unwrap();
    let mut runner = runner(dir.path());
    until_open(&mut runner, "the first output");

    runner.engine(EngineEvent::DeviceLost {
        why: "gone".into(),
        cause: Loss::Gone,
    });
    assert!(!runner.core.output_back());
    until_open(&mut runner, "the output opened anew");
}

fn opened(id: &str) -> Opened {
    Opened {
        id: id.into(),
        held: klang_engine::Held::Asked,
        sharing: klang_engine::Sharing::Shared,
        rate: 48_000,
        format: klang_engine::Format::F32,
    }
}

/// Never the real `pactl`: the engine's stand-in, naming one sink without a port.
fn stand_in(dir: &Path) -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/fixtures/fake-pactl.sh");
    let program = dir.join("pactl");
    std::os::unix::fs::symlink(script, &program).unwrap();
    std::fs::write(dir.join("default"), "example").unwrap();
    std::fs::write(dir.join("sinks"), r#"[{"name": "example"}]"#).unwrap();
    program.to_str().unwrap().into()
}

#[test]
fn the_servers_own_devices_are_heard_as_the_sink_behind_them() {
    let dir = tempfile::tempdir().unwrap();
    for id in ["alsa:default", "alsa:pipewire", "alsa:pulse"] {
        let folder = tempfile::tempdir().unwrap();
        let mut runner = runner(dir.path());
        runner.devices = device::Devices::asking(stand_in(folder.path()));
        let start = Instant::now();
        loop {
            let (.., device) = runner.output_now(Some(opened(id)));
            if let Some(device) = device {
                assert_eq!(device.id, "sink:example", "{id}");
                break;
            }
            assert!(start.elapsed() < PATIENCE, "{id}: never known");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A steady tone as the engine renders it, and how loud.
fn loudness(engine: &Engine) -> f32 {
    // Past the glide of new sound settings.
    engine.render(48_000).expect("offline");
    let out = engine.render(4_800).expect("offline");
    (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt()
}

/// Another device: its sound reaches the engine, the service is told and the status
/// names it.
#[test]
fn a_switch_of_the_device_reaches_engine_service_and_status() {
    let dir = tempfile::tempdir().unwrap();
    let (mut runner, told) = runner_told(dir.path());
    let config = runner.applied.engine();
    runner.parts.engine = Engine::offline(config, 48_000);
    runner.parts.engine.set(tone(dir.path()));
    runner.output_now(Some(opened("alsa:front:CARD=A")));
    let loud = loudness(&runner.parts.engine);
    runner.parts.settings.change(|settings| {
        let quiet = crate::DeviceEq {
            preamp_db: -20.0,
            ..Default::default()
        };
        settings
            .device_eqs
            .insert("alsa:front:CARD=B".into(), quiet);
    });
    told.try_iter().count();

    let (.., device) = runner.output_now(Some(opened("alsa:front:CARD=B")));
    let share = loudness(&runner.parts.engine) / loud;
    assert!((share - 0.1).abs() < 0.02, "{share}");
    assert!(told.try_iter().any(|event| event == Event::DeviceSound));
    assert_eq!(device.map(|d| d.id).as_deref(), Some("alsa:front:CARD=B"));
}

#[test]
fn the_status_names_the_device_heard_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut runner = runner(dir.path());
    until_open(&mut runner, "the first output");
    runner.tick();
    let status = runner.wires.status.lock().unwrap();
    let device = status.eq_device.as_ref().map(|d| d.id.as_str());
    assert_eq!(device, Some(SILENT));
}
