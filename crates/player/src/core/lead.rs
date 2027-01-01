//! The song leading the scene, and what stands for it until the engine plays it: a card
//! that follows each song's rate begins it a moment late.

use klang_dsp::Plan;
use klang_engine::{Ramp, Side, Source};
use klang_navidrome::Song;

use super::next::waiting;
use super::{Core, Want};

/// The song leading the scene.
pub(super) struct Lead {
    pub(super) id: String,
    pub(super) song: Song,
    /// Its entry in the queue.
    pub(super) key: Option<u32>,
    /// Where it is now (not the furthest second heard).
    pub(super) position_s: f64,
    /// How long the engine found it to be.
    pub(super) length_s: Option<f64>,
    pub(super) onset: Onset,
}

/// How far the lead is from sounding.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Onset {
    /// Placed from silence: nothing is named before the engine says it began.
    Awaited,
    /// Placed over a song that was on.
    Replaces,
    /// What followed the song that ended: it leads already.
    Follows,
    /// The engine said it began.
    Begun,
}

impl Onset {
    /// Whether it is shown as the song playing.
    pub(super) fn on(self) -> bool {
        self != Onset::Awaited
    }
}

impl Core {
    /// Where the lead stands while the engine follows no source of it (not begun yet, or
    /// just ended), and how long it is.
    pub(crate) fn unheard(&self, followed: Option<&str>) -> Option<(f64, Option<f64>)> {
        // A station has no length, and nothing of it is heard before its source is.
        if matches!(self.want, Want::Live) {
            let sounds = followed.is_some() && followed == self.air_source();
            return (!sounds).then_some((0.0, None));
        }
        let lead = self.lead.as_ref()?;
        if followed == Some(lead.id.as_str()) {
            return None;
        }
        let length = (lead.song.duration_s > 0).then(|| f64::from(lead.song.duration_s));
        Some((lead.position_s, length))
    }

    /// The song the status names: [`Core::playing`], or the one a waiting queue is just
    /// bringing back. Its second is shown already; unnamed it would read 0:00.
    pub(crate) fn named(&self, followed: Option<&str>) -> Option<Song> {
        self.playing(followed).or_else(|| {
            let lead = self.lead.as_ref().filter(|lead| lead.position_s > 0.0)?;
            Some(lead.song.clone())
        })
    }

    /// Whether another song than the lead is wanted and not placed yet.
    pub(super) fn making_way(&self) -> bool {
        let (Some(lead), Want::Single(wanted)) = (&self.lead, &self.want) else {
            return false;
        };
        wanted.id != lead.song.id
    }

    /// The second of the lead the engine has rendered to: what is planned into it must lie
    /// past that, not only past what is heard.
    pub(super) fn rendered_s(&self) -> f64 {
        let Some(lead) = self.lead.as_ref() else {
            return 0.0;
        };
        // Before it began, the engine's lead is of the source before.
        match lead.onset {
            Onset::Begun => lead.position_s + self.ahead_s,
            _ => lead.position_s,
        }
    }

    /// Where a lead that has not begun yet will start.
    pub(super) fn unbegun_s(&self) -> Option<f64> {
        let lead = self.lead.as_ref()?;
        (lead.onset != Onset::Begun).then_some(lead.position_s)
    }

    /// A seek in the lead ends the mix into it. Before it has begun: it starts there, and
    /// only from there is it heard.
    pub(super) fn sought(&mut self, seconds: f64) {
        // A station is sought on its tape.
        if matches!(self.want, Want::Live) {
            return self.air_sought(seconds);
        }
        self.call_off();
        if let Some(id) = self.lead.as_ref().map(|lead| lead.id.clone()) {
            self.end_way_back(&id);
        }
        self.mixed = None;
        let Some(lead) = self.lead.as_mut() else {
            return;
        };
        if lead.onset == Onset::Begun {
            let id = lead.id.clone();
            return self.leave_behind(&id);
        }
        lead.position_s = seconds.max(0.0);
        self.begun.insert(lead.id.clone(), lead.position_s);
    }

    /// `lead` comes in over `seconds` while every single song sounding leads out.
    pub(super) fn fade_in(&mut self, mut lead: Source, seconds: f64) {
        let plan = Plan::crossfade(seconds, seconds);
        let ramp = |side| Ramp {
            plan: plan.clone(),
            side,
            clock: lead.id.clone(),
        };
        let mut sources: Vec<Source> = Vec::new();
        for mut source in std::mem::take(&mut self.scene) {
            if waiting(&source) {
                continue;
            }
            source.ramps.retain(|ramp| ramp.side == Side::Incoming);
            source.ramps.push(ramp(Side::Outgoing));
            sources.push(source);
        }
        lead.ramps.push(ramp(Side::Incoming));
        sources.push(lead);
        self.set_scene(sources, 0.0);
    }
}
