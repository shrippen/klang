//! How the song after the lead joins the scene.

use klang_dsp::Plan;
use klang_engine::{Begin, Source, Transition};

use super::{Next, PLAN_MARGIN_S};
use crate::mixer::Made;

/// When a source following `lead` begins, the plan both follow, where it starts.
pub(super) fn follow(lead: &str, transition: &Transition) -> (Begin, Option<Plan>, f64) {
    let lead = lead.to_string();
    match transition {
        Transition::Gapless => (Begin::AfterEnd(lead), None, 0.0),
        Transition::Crossfade(seconds) => (
            Begin::BeforeEnd {
                source: lead,
                seconds: *seconds,
            },
            Some(Plan::crossfade(*seconds, *seconds)),
            0.0,
        ),
        Transition::Now(seconds) => (Begin::Now, Some(Plan::crossfade(*seconds, *seconds)), 0.0),
        Transition::Plan(plan) => (
            Begin::At {
                source: lead,
                at_s: plan.start,
            },
            Some(plan.clone()),
            plan.entry,
        ),
    }
}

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
