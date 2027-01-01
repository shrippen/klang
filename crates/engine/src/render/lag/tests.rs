//! The render thread's lag, on the silent device with a latency the test sets.

use std::sync::atomic::Ordering;

use klang_dsp::{Head, Layout};
use rtrb::{Consumer, RingBuffer};

use super::super::IDLE;
use super::super::tests::{OTHER, render_of, want};
use super::*;
use crate::deck::{Decoding, Opener};
use crate::mix::{BLOCK, Mixer};
use crate::output::Output;
use crate::pace::Pace;
use crate::testwav::music;
use crate::{Command, Config, Scene, Sharing, Source, Track};

const LATENCY: Duration = Duration::from_millis(200);

/// A render thread whose output has no stream to tell a latency of its own.
fn render_with(latency: Duration) -> Render {
    let (mut render, _told) = render_of(want(Some(OTHER), Sharing::Shared));
    render.out = Output::closed(Layout::Stereo);
    let micros = latency.as_micros() as u64;
    render.out.latency_us.store(micros, Ordering::Relaxed);
    render
}

/// The levels wait as long as the device says, the place no longer than it is believed.
#[test]
fn a_latency_beyond_belief_holds_the_place_no_longer() {
    let mut render = render_with(Duration::from_secs(3600));
    let now = Instant::now();
    assert_eq!(render.latency(), Duration::from_secs(3600));
    assert_eq!(
        render.unheard_frames(now),
        frames(Duration::from_secs(3), render.out.rate)
    );
}

/// A slow device's levels wait without the render thread asking for more room.
#[test]
fn the_levels_of_a_slow_device_wait_in_the_room_there_is() {
    let mut render = render_with(Duration::from_secs(3));
    let room = render.heard.capacity();
    let blocks = 3 * render.out.rate as usize / crate::mix::BLOCK;
    for _ in 0..blocks {
        render.render_block();
    }
    assert!(!render.heard.is_empty(), "no levels");
    assert_eq!(render.heard.capacity(), room);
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

const PERIOD_US: u64 = 10_000;

/// A speaker that takes a block of `render`'s ring at a time.
struct Speaker {
    ring: Consumer<f32>,
    /// Frames it took.
    taken: usize,
}

impl Speaker {
    fn of(render: &mut Render) -> Speaker {
        let room = render.out.rate as usize * 2;
        let (into, ring) = RingBuffer::new(room);
        render.out.ring = into;
        Speaker { ring, taken: 0 }
    }

    /// Takes a block, `render` fills up as far as its lead has it: where the lead song is
    /// told to be, heard and rendered, and the frames left in the ring.
    fn play(&mut self, render: &mut Render) -> (f64, f64, usize) {
        let channels = render.out.layout.channels();
        for _ in 0..BLOCK * channels {
            if self.ring.pop().is_err() {
                break;
            }
            self.taken += 1;
        }
        // The clock does not hold this test back, only the lead does.
        render.pace = Pace::new(render.out.rate, 1000.0, Instant::now());
        while render.wants_block() {
            render.render_block();
        }
        render.publish();
        let status = render.wires.status.lock().expect("the status");
        (status.position_s, status.rendered_s, render.ahead_frames())
    }
}

/// The lead shrinks while a head is followed and grows again after: the place heard stays
/// with what the speaker took, the place rendered as far ahead of it as the way is long.
#[test]
fn a_short_lead_moves_neither_place() {
    let dir = tempfile::tempdir().unwrap();
    let mut render = render_with(LATENCY);
    render.out.period_us.store(PERIOD_US, Ordering::Relaxed);
    // Faster than the song plays, the decode pool may fall behind: the song would stand.
    let opener = Opener {
        rate: render.out.rate,
        decoding: Decoding::Inline,
    };
    let events = render.wires.events.clone();
    render.mixer = Mixer::new(opener, render.out.layout, &Config::default(), events);
    let mut speaker = Speaker::of(&mut render);
    let track = Track {
        id: "a".into(),
        path: music(dir.path(), "a", 20),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    render.obey(Command::Set(Scene {
        sources: vec![Source::new("a", track)],
        glide_s: 0.0,
        hurry: None,
    }));
    let rate = f64::from(render.out.rate);
    let channels = render.out.layout.channels() as f64;
    let chain = render.mixer.latency();
    let way = |ring: usize| {
        let frames = ring + chain;
        frames as f64 / rate + LATENCY.as_secs_f64()
    };

    let limit = Instant::now() + Duration::from_secs(5);
    while speaker.play(&mut render).0 < 0.2 {
        assert!(Instant::now() < limit, "never heard");
        std::thread::sleep(IDLE);
    }
    // What the speaker took past the place told: the same all along.
    let offset = |speaker: &Speaker, at: f64| speaker.taken as f64 / channels / rate - at;
    let at = speaker.play(&mut render).0;
    let before = offset(&speaker, at);

    let mut rings = Vec::new();
    for head in [None, Some(Head::default()), None] {
        render.obey(Command::Head(head));
        let mut left = 0;
        for _ in 0..60 {
            let (heard, rendered, ring) = speaker.play(&mut render);
            let off = offset(&speaker, heard) - before;
            assert!(
                off.abs() < 0.001,
                "heard is {off} s off, {ring} in the ring"
            );
            let off = rendered - heard - way(ring);
            assert!(
                off.abs() < 0.001,
                "rendered is {off} s off, {ring} in the ring"
            );
            left = ring;
        }
        rings.push(left);
    }
    assert!(rings[1] * 3 < rings[0], "no shorter lead: {rings:?}");
    assert!(rings[2] > rings[1] * 3, "no longer again: {rings:?}");
}
