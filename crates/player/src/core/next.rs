//! How the song after the lead joins the scene.

use klang_engine::{Begin, Source};

use super::{Next, PLAN_MARGIN_S};
use crate::mixer::{Made, Transition};

/// A plan starting before `position` plus a margin becomes a crossfade of `crossfade_s`.
pub(super) fn settle(next: &mut Next, position: f64, crossfade_s: f64) {
    let Transition::Plan(plan) = &next.transition else {
        return;
    };
    if plan.start >= position + PLAN_MARGIN_S {
        return;
    }
    next.transition = Transition::Crossfade(crossfade_s);
    next.made = Made::Crossfade {
        why: "the mix point had passed".into(),
    };
}

/// Whether `source` has not begun yet when placed: it waits for another.
pub(super) fn waiting(source: &Source) -> bool {
    !matches!(source.begin, Begin::Now)
}

/// Whether `source` waits for `id` to begin.
pub(super) fn waits_on(source: &Source, id: &str) -> bool {
    match &source.begin {
        Begin::Now => false,
        Begin::At { source, .. } | Begin::BeforeEnd { source, .. } | Begin::AfterEnd(source) => {
            source == id
        }
    }
}
