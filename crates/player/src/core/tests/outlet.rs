//! The sound card goes away while music plays.

use super::*;

fn lost(run: &mut Run) -> Vec<Outlet> {
    let why = "gone".into();
    let effects = run.engine(EngineEvent::DeviceLost { why });
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Output(outlet) => Some(outlet),
            _ => None,
        })
        .collect()
}

#[test]
fn a_lost_card_is_opened_again_then_the_default() {
    let mut run = Run::new();
    run.playing("a");

    // The chosen one is opened anew: gone from the list, that is the default already.
    assert_eq!(lost(&mut run), [Outlet::Chosen]);
    assert_eq!(lost(&mut run), [Outlet::Default]);
    assert_eq!(lost(&mut run), [], "without end");

    run.now += LOST_AGAIN * 2;
    assert_eq!(lost(&mut run), [Outlet::Chosen], "later it counts anew");
}
