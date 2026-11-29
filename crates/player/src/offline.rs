//! Two local files mixed into each other, without any server: for trying out the engine,
//! the DSP and the smart mix on files at hand.

use std::path::Path;

use klang_engine::{Engine, Event as EngineEvent, Track, Transition};

use crate::mixer::{Made, plan_files};
use crate::settings::Settings;

/// Seconds of `a` played before the mix, so the transition is heard soon.
const LEAD_IN_S: f64 = 15.0;

/// Plays the end of `a` into `b` with the mix the settings choose, and returns how it was
/// made. Blocks until `b` has played `after_s` seconds.
pub fn mix_files(a: &Path, b: &Path, settings: &Settings, after_s: f64) -> Result<Made, String> {
    let (transition, made) = plan_files(a, b, &settings.mix);
    let engine = Engine::start(klang_engine::Config {
        device: settings.output.device.clone(),
        layout: settings.output.layout,
        dsp: settings.dsp.clone(),
        volume: settings.output.volume,
    })
    .map_err(|e| e.to_string())?;

    let track = |id: &str, path: &Path| Track {
        id: id.into(),
        path: path.to_path_buf(),
        gain_db: 0.0,
        length_s: None,
    };
    let start = match &transition {
        Transition::Plan(plan) => plan.start,
        _ => f64::MAX,
    };

    engine.play(track("a", a));
    engine.queue(track("b", b), transition);
    wait_started(&engine, "a")?;
    let length = engine.status().length_s.unwrap_or(0.0);
    engine.seek((start.min(length) - LEAD_IN_S).max(0.0));

    wait_started(&engine, "b")?;
    std::thread::sleep(std::time::Duration::from_secs_f64(after_s));
    Ok(made)
}

fn wait_started(engine: &Engine, id: &str) -> Result<(), String> {
    for event in engine.events() {
        match event {
            EngineEvent::Started { id: started } if started == id => return Ok(()),
            EngineEvent::Failed { why, .. } => return Err(why),
            EngineEvent::DeviceLost { why } => return Err(why),
            _ => {}
        }
    }
    Err("the engine stopped".into())
}
