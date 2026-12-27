//! The render thread's steps to another rate, the card stood in for by the silent device
//! and a ring the test empties itself.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use crossbeam_channel::Receiver;
use klang_dsp::Layout;
use rtrb::{Consumer, RingBuffer};

use super::*;
use crate::output;
use crate::render::Wires;
use crate::testwav::{RATE, dir, tone_rated};
use crate::{Command, Config, Scene, Sharing, Source, Track};

const HIRES: u32 = 96_000;
const LATENCY: Duration = Duration::from_millis(50);

fn wanted(rates: Rates) -> Wanted {
    Wanted {
        device: Some("alsa:null".into()),
        sharing: Sharing::Shared,
        rates,
        rate: None,
        layout: Layout::Stereo,
    }
}

/// The silent device as if it were a card alone at `rate` that also does [`HIRES`].
fn card(rate: u32) -> Output {
    let (events, _told) = crossbeam_channel::unbounded();
    let mut out = output::open(
        &wanted(Rates::Follow),
        None,
        &mut Lingering::default(),
        events,
    )
    .expect("the silent device");
    out.rate = rate;
    out.offered = Offered::exact(&[RATE, HIRES]);
    out
}

/// A render whose mixer wishes for [`HIRES`], its ring still holding what was rendered.
/// The test's files: a deck may open them anew, so they stay until it ends.
struct Files(PathBuf);

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wishing(name: &str) -> (Render, Consumer<f32>, Receiver<Event>, Files) {
    let (_commands, commands) = crossbeam_channel::unbounded();
    let (events, told) = crossbeam_channel::unbounded();
    let (levels, _heard) = crossbeam_channel::bounded(1);
    let wires = Wires {
        commands,
        events,
        levels,
        status: Arc::default(),
    };
    let mut render = Render::new(card(RATE), wanted(Rates::Follow), &Config::default(), wires);
    let (ring, consumer) = RingBuffer::new(RATE as usize);
    render.out.ring = ring;
    // Its own: the silent device's callback keeps writing the other one.
    render.out.latency_us = Arc::new(AtomicU64::new(LATENCY.as_micros() as u64));

    let dir = dir(name);
    let track = Track {
        id: "a".into(),
        path: tone_rated(&dir, "a", HIRES, HIRES, 440.0),
        gain_db: 0.0,
        length_s: None,
        growing: None,
    };
    render.mixer.handle(Command::Set(Scene {
        sources: vec![Source::new("a", track)],
        glide_s: 0.0,
    }));
    let limit = Instant::now() + Duration::from_secs(5);
    while render.mixer.wish().is_none() {
        assert!(Instant::now() < limit, "never wished");
        let block = render.mixer.render(|_| {});
        if render.out.ring.slots() >= block.len() {
            block.iter().for_each(|&sample| {
                let _ = render.out.ring.push(sample);
            });
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    (render, consumer, told, Files(dir))
}

fn drain(ring: &mut Consumer<f32>) {
    while ring.pop().is_ok() {}
}

#[test]
fn the_card_plays_out_before_it_changes() {
    let (mut render, mut ring, _told, _files) = wishing("retune-drain");
    let mut asked = Vec::new();
    let mut open = |wanted: &Wanted, _: Option<Reserved>, _: &mut Lingering| {
        asked.push(wanted.rate);
        Ok(card(HIRES))
    };
    let start = Instant::now();

    assert_eq!(render.tune(start, &mut open), Card::PlaysOut);
    drain(&mut ring);
    let empty = start + Duration::from_millis(10);
    assert_eq!(render.tune(empty, &mut open), Card::PlaysOut);
    let early = empty + LATENCY / 2;
    assert_eq!(render.tune(early, &mut open), Card::PlaysOut);
    assert_eq!(render.tune(empty + LATENCY, &mut open), Card::Takes);

    assert_eq!(asked, [Some(HIRES)]);
    assert_eq!(render.out.rate, HIRES);
    assert_eq!(render.mixer.wish(), None);
}

#[test]
fn a_ring_nobody_empties_is_not_waited_for_forever() {
    let (mut render, _ring, _told, _files) = wishing("retune-stuck");
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| Ok(card(HIRES));
    let start = Instant::now();

    assert_eq!(render.tune(start, &mut open), Card::PlaysOut);
    assert_eq!(render.tune(start + DRAIN_LIMIT, &mut open), Card::Takes);
    assert_eq!(render.out.rate, HIRES);
}

#[test]
fn a_rate_that_does_not_open_leaves_the_old_one() {
    let (mut render, _ring, told, _files) = wishing("retune-refused");
    let mut asked = Vec::new();
    let mut open = |wanted: &Wanted, _: Option<Reserved>, _: &mut Lingering| {
        asked.push(wanted.rate);
        match wanted.rate {
            Some(HIRES) => Err(Error::Device("not at this rate".into())),
            _ => Ok(card(RATE)),
        }
    };

    render.change_rate(HIRES, &mut open);
    for _ in 0..20 {
        let _ = render.mixer.render(|_| {});
    }

    assert_eq!(asked, [Some(HIRES), Some(RATE)]);
    assert_eq!(render.mixer.wish(), None, "asked for again");
    let seen: Vec<Event> = told.try_iter().collect();
    assert_eq!(seen, [Event::Started { id: "a".into() }]);
}

#[test]
fn with_neither_rate_the_device_is_lost() {
    let (mut render, _ring, told, _files) = wishing("retune-lost");
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| Err(Error::NoDevice);

    render.change_rate(HIRES, &mut open);

    let lost = Event::DeviceLost {
        why: Error::NoDevice.to_string(),
        cause: Loss::Gone,
    };
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [lost]);
}

#[test]
fn a_pause_calls_the_change_off() {
    let (mut render, mut ring, _told, _files) = wishing("retune-pause");
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| -> Result<Output, Error> {
        panic!("opened while paused")
    };
    let start = Instant::now();
    assert_eq!(render.tune(start, &mut open), Card::PlaysOut);

    render.mixer.handle(Command::Pause);
    drain(&mut ring);
    assert_eq!(render.tune(start + DRAIN_LIMIT, &mut open), Card::Takes);
}

#[test]
fn only_a_card_asked_to_follow_does() {
    assert!(follows(&card(RATE), &wanted(Rates::Follow)).any());
    assert!(!follows(&card(RATE), &wanted(Rates::Fixed)).any());
    let (events, _told) = crossbeam_channel::unbounded();
    let shared = output::open(
        &wanted(Rates::Follow),
        None,
        &mut Lingering::default(),
        events,
    )
    .expect("the silent device");
    assert!(!follows(&shared, &wanted(Rates::Follow)).any());
}

#[test]
fn opening_anew_keeps_the_songs_rate() {
    let (mut render, _ring, _told, _files) = wishing("retune-keep");
    render.out.rate = HIRES;
    let kept = render.keeping_rate(wanted(Rates::Follow));
    assert_eq!(kept.rate, Some(HIRES));
    assert_eq!(render.keeping_rate(wanted(Rates::Fixed)).rate, None);
}
