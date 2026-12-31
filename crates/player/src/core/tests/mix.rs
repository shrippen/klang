//! When what follows comes in.

use klang_dsp::Plan;

use super::Run;
use crate::core::Input;
use crate::mixer::{Made, Transition};

mod jump;

/// Seeked back before the mix point: the plan is still ahead.
#[test]
fn a_plan_still_ahead_after_seeking_back_is_kept() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    for seconds in [100.0, 20.0] {
        let id = id.clone();
        run.step(Input::Position { id, seconds });
    }
    let plan = Plan {
        pitch: None,
        start: 99.0,
        ..Plan::crossfade(8.0, 8.0)
    };

    run.picked("b", Transition::Plan(plan));

    let made = run.core.next().map(|(_, made)| made);
    assert_eq!(made, Some(Made::Here), "the plan was dropped");
}

/// Heard still before the mix point, rendered past it.
#[test]
fn a_plan_the_engine_has_rendered_past_is_not_kept() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Ahead(1.0));
    run.step(Input::Position { id, seconds: 96.5 });
    let plan = Plan {
        start: 99.0,
        ..Plan::crossfade(8.0, 8.0)
    };

    run.picked("b", Transition::Plan(plan));

    let made = run.core.next().map(|(_, made)| made);
    assert!(matches!(made, Some(Made::Crossfade { .. })), "{made:?}");
}
