//! Where two songs meet in a transition, second by second, for what shows it. It only reads
//! what the core has planned; nothing is decided here.
//!
//! ```text
//!  seconds into the mix   t <  0       0 ──────────── length        > length
//!  seconds of `from`      from_s + t   from_s … (its plan's speeds)  it is gone
//!  seconds of `to`        not begun    to_s … (its plan's speeds)    goes on by 1, or by
//!                                                                    its way back to 1
//! ```
//!
//! The points of `path` lie where the speeds bend: between two of them both songs move
//! evenly, before the first and after the last at their own speed (1).

use klang_dsp::{Plan, WayBack};
use klang_navidrome::Song;

use super::{Core, Pick};
use crate::mixer::Transition;

/// Seconds between the samples of a plan's speeds, and between the points made of them.
const INTEGRATE_S: f64 = 0.05;
const POINT_S: f64 = 0.5;
/// A point the line between its neighbours misses by less is left out.
const EVEN_S: f64 = 0.002;

/// The way back a source is on, and the second of its song it began at.
type Under = Option<(f64, WayBack)>;

/// A transition from the song `from` into the song `to`.
#[derive(Debug, Clone, PartialEq)]
pub struct Handover {
    pub from: Song,
    pub to: Song,
    pub path: Vec<Meeting>,
}

/// `t` seconds after the mix begins, the second of each song that is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meeting {
    pub t: f64,
    pub from_s: f64,
    pub to_s: f64,
}

/// The path of `transition` out of a song `length_s` long; `None` without that length
/// where the mix is counted from its end. `under` is the way back the song going out is on,
/// and the second it began at.
fn path(transition: &Transition, length_s: f64, under: Under) -> Option<Vec<Meeting>> {
    let meeting = |t, from_s, to_s| Meeting { t, from_s, to_s };
    let ends = |seconds: f64| {
        let length = seconds.min(length_s).max(0.0);
        (length_s > 0.0).then_some((length, length_s - length))
    };
    match transition {
        Transition::Gapless => ends(0.0).map(|(_, start)| vec![meeting(0.0, start, 0.0)]),
        Transition::Crossfade(seconds) => ends(*seconds).map(|(length, start)| {
            vec![meeting(0.0, start, 0.0), meeting(length, length_s, length)]
        }),
        Transition::Plan(plan) => Some(planned(plan, None, under)),
        Transition::OnBeat(plan, back) => Some(planned(plan, back.as_ref(), under)),
    }
}

/// `path` as it ran with the mix begun `from_s` seconds into the song going out, which
/// is over at `length_s`: a moment already past begins the mix where the song is.
///
/// Planned from 195.5 of 201.5 s, begun at 199.5: from_s 199.5 … 201.5, over after 2 s.
fn begun_at(mut path: Vec<Meeting>, from_s: f64, length_s: f64) -> Vec<Meeting> {
    let late = from_s - path[0].from_s;
    for point in &mut path {
        point.from_s += late;
    }
    let over = path.iter().position(|point| point.from_s > length_s);
    let Some(over) = over.filter(|_| length_s > 0.0) else {
        return path;
    };
    let after = path[over];
    path.truncate(over.max(1));
    let last = path[path.len() - 1];
    let share = (length_s - last.from_s) / (after.from_s - last.from_s);
    if share > 0.0 && share.is_finite() {
        path.push(Meeting {
            t: last.t + (after.t - last.t) * share,
            from_s: length_s,
            to_s: last.to_s + (after.to_s - last.to_s) * share,
        });
    }
    path[0].from_s = path[0].from_s.min(length_s);
    path
}

/// Each deck moves by its speed, which the plan gives over the mix's seconds and a way back
/// multiplies: the incoming one as long as its `back` takes. After the mix the outgoing one
/// stays where it left.
fn planned(plan: &Plan, back: Option<&WayBack>, under: Under) -> Vec<Meeting> {
    // When the mix begins, on the way back of the song going out.
    let under = under.map(|(entry, way)| (way, way.time_of(plan.start - entry)));
    let speeds = |t: f64| {
        let from = under.map_or(1.0, |(way, begun)| way.speed(begun + t));
        let to = back.map_or(1.0, |way| way.speed(t));
        (
            f64::from(plan.outgoing_at(t).speed) * from,
            f64::from(plan.incoming_at(t).speed) * to,
        )
    };
    let end = back.map_or(plan.length, |way| way.end_s().max(plan.length));
    let each = (POINT_S / INTEGRATE_S).round() as usize;

    let mut at = Meeting {
        t: 0.0,
        from_s: plan.start,
        to_s: plan.entry,
    };
    let mut points = vec![at];
    let mut step = 0;
    while at.t < end {
        step += 1;
        let mut t = (step as f64 * INTEGRATE_S).min(end);
        // A point on the mix's end, where the outgoing song stops.
        if at.t < plan.length {
            t = t.min(plan.length);
        }
        let dt = t - at.t;
        let (before, after) = (speeds(at.t), speeds(t));
        at.t = t;
        at.to_s += dt * (before.1 + after.1) / 2.0;
        if t <= plan.length {
            at.from_s += dt * (before.0 + after.0) / 2.0;
        }
        if step % each == 0 || t == plan.length || t == end {
            points.push(at);
        }
    }
    thinned(points)
}

/// Without the points that lie on the line between their neighbours.
fn thinned(points: Vec<Meeting>) -> Vec<Meeting> {
    let on_line = |a: Meeting, b: Meeting, p: Meeting| {
        let share = (p.t - a.t) / (b.t - a.t);
        let from = a.from_s + (b.from_s - a.from_s) * share;
        let to = a.to_s + (b.to_s - a.to_s) * share;
        (from - p.from_s).abs() < EVEN_S && (to - p.to_s).abs() < EVEN_S
    };
    let mut kept = vec![points[0]];
    let mut from = 0;
    for next in 2..points.len() {
        let (a, b) = (points[from], points[next]);
        if !points[from + 1..next].iter().all(|p| on_line(a, b, *p)) {
            from = next - 1;
            kept.push(points[from]);
        }
    }
    if points.len() > 1 {
        kept.push(points[points.len() - 1]);
    }
    kept
}

impl Core {
    /// How long the lead is: as the engine measured it, else as the server says.
    pub(super) fn lead_length(&self) -> f64 {
        let Some(lead) = &self.lead else {
            return 0.0;
        };
        lead.length_s
            .unwrap_or_else(|| f64::from(lead.song.duration_s))
    }

    /// The transition into what follows, once it waits in the scene.
    pub(crate) fn upcoming(&self) -> Option<Handover> {
        let (Some(lead), Pick::Ready(next)) = (&self.lead, &self.pick) else {
            return None;
        };
        self.scene.iter().find(|source| source.id == next.id)?;
        let under = self.way_back(&lead.id);
        Some(Handover {
            from: lead.song.clone(),
            to: next.song.clone(),
            path: path(&next.transition, self.lead_length(), under)?,
        })
    }

    /// The transition the song playing came in by.
    pub(crate) fn mixed(&self) -> Option<Handover> {
        let lead = self.lead.as_ref()?;
        let (_, mixed) = self.mixed.as_ref().filter(|(to, _)| *to == lead.id)?;
        Some(mixed.clone())
    }

    /// What follows takes over: how it came in is kept, from where the mix really began.
    pub(super) fn note_mixed(&mut self) {
        let began = self.mix_began.take();
        let next = match &self.pick {
            Pick::Ready(next) => Some(next.id.clone()),
            _ => None,
        };
        self.mixed = self.upcoming().zip(next).map(|(mut mixed, to)| {
            if let Some((_, from_s)) = began.filter(|(id, _)| *id == to) {
                mixed.path = begun_at(mixed.path, from_s, self.lead_length());
            }
            (to, mixed)
        });
    }

    /// The engine says how long the source `id` is.
    pub(super) fn measured(&mut self, id: &str, length_s: f64) {
        if let Some(lead) = self.lead.as_mut().filter(|lead| lead.id == id) {
            lead.length_s = Some(length_s);
        }
    }
}
