//! Two local files mixed into each other, without any server: for trying out the engine,
//! the DSP and the smart mix on files at hand.

use std::path::Path;

use klang_engine::{Engine, Event as EngineEvent, Ramp, Scene, Side, Source, Track};

use crate::mixer::{Made, Transition, plan_files};
use crate::settings::Settings;

/// Seconds of `a` played before the mix, so the transition is heard soon.
const LEAD_IN_S: f64 = 15.0;

/// Plays the end of `a` into `b` with the mix the settings choose, and returns how it was
/// made. Blocks until `b` has played `after_s` seconds.
pub fn mix_files(a: &Path, b: &Path, settings: &Settings, after_s: f64) -> Result<Made, String> {
    let (transition, made) = plan_files(a, b, &settings.mix);
    let engine = Engine::start(settings.engine()).map_err(|e| e.to_string())?;

    let start = match &transition {
        Transition::Plan(plan) => plan.start,
        _ => f64::MAX,
    };
    engine.set(scene(a, b, &transition));
    wait_started(&engine, "a")?;
    let length = engine.status().length_s.unwrap_or(0.0);
    engine.seek((start.min(length) - LEAD_IN_S).max(0.0));

    wait_started(&engine, "b")?;
    std::thread::sleep(std::time::Duration::from_secs_f64(after_s));
    Ok(made)
}

/// `a` now, `b` following it as `transition` says: `a` leads out along the plan's
/// curves while `b` comes in along them.
fn scene(a: &Path, b: &Path, transition: &Transition) -> Scene {
    let track = |id: &str, path: &Path| Track {
        id: id.into(),
        path: path.to_path_buf(),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    let (begin, plan, start_s) = transition.follow("a");
    let ramp = |side| {
        plan.clone().map(|plan| Ramp {
            plan,
            side,
            clock: "b".into(),
        })
    };
    let lead = Source {
        ramps: ramp(Side::Outgoing).into_iter().collect(),
        ..Source::new("a", track("a", a))
    };
    let next = Source {
        start_s,
        begin,
        ramps: ramp(Side::Incoming).into_iter().collect(),
        ..Source::new("b", track("b", b))
    };
    Scene {
        sources: vec![lead, next],
        glide_s: 0.0,
        hurry: None,
    }
}

fn wait_started(engine: &Engine, id: &str) -> Result<(), String> {
    for event in engine.events() {
        match event {
            EngineEvent::Started { id: started } if started == id => return Ok(()),
            EngineEvent::Failed { why, .. } => return Err(why),
            EngineEvent::DeviceLost { why, .. } => return Err(why),
            _ => {}
        }
    }
    Err("the engine stopped".into())
}

#[cfg(test)]
mod tests {
    use klang_dsp::Plan;
    use klang_engine::Begin;

    use super::*;

    #[test]
    fn b_follows_a_along_the_plan() {
        let plan = Plan::crossfade(120.0, 8.0);
        let scene = scene(
            Path::new("a.flac"),
            Path::new("b.flac"),
            &Transition::Plan(plan.clone()),
        );
        let [a, b] = &scene.sources[..] else {
            panic!("two sources: {scene:?}");
        };
        assert_eq!(a.ramps[0].side, Side::Outgoing);
        assert_eq!(b.ramps[0].side, Side::Incoming);
        assert_eq!(
            b.begin,
            Begin::At {
                source: "a".into(),
                at_s: plan.start
            }
        );
    }
}
