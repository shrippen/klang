//! The render thread's lag, on the silent device with a latency the test sets.

use std::sync::atomic::Ordering;

use klang_dsp::Layout;

use super::super::tests::{OTHER, render_of, want};
use super::*;
use crate::output::Output;
use crate::{Command, Sharing};

const LATENCY: Duration = Duration::from_millis(200);

/// A render thread whose output has no stream to tell a latency of its own.
fn render_with(latency: Duration) -> Render {
    let (mut render, _told) = render_of(want(Some(OTHER), Sharing::Shared));
    render.out = Output::closed(Layout::Stereo);
    let micros = latency.as_micros() as u64;
    render.out.latency_us.store(micros, Ordering::Relaxed);
    render
}

#[test]
fn a_latency_beyond_belief_is_capped() {
    let mut render = render_with(Duration::from_secs(3600));
    let now = Instant::now();
    assert_eq!(
        render.unheard_frames(now),
        frames(MOST_LATENCY, render.out.rate)
    );
}

/// The ring is empty and nothing more comes: what the device holds plays out.
#[test]
fn paused_the_devices_share_runs_out() {
    let mut render = render_with(LATENCY);
    let rate = render.out.rate;
    let now = Instant::now();
    assert_eq!(render.unheard_frames(now), frames(LATENCY, rate));

    render.obey(Command::Pause);
    while !render.mixer.silent() {
        render.mixer.render(|_| {});
    }
    assert_eq!(render.unheard_frames(now), frames(LATENCY, rate));
    let half = now + LATENCY / 2;
    assert_eq!(render.unheard_frames(half), frames(LATENCY / 2, rate));
    assert_eq!(render.unheard_frames(now + LATENCY * 2), 0);
}
