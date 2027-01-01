//! The render thread's steps to another rate, the card stood in for by the silent device
//! and a ring the test empties itself.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use crossbeam_channel::Receiver;
use klang_dsp::Layout;
use rtrb::{Consumer, RingBuffer};

use super::*;
use crate::output;
use crate::render::Wires;
use crate::testwav::{RATE, tone_rated};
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
/// The folder holds the test's files: a deck may open them anew, so it is kept.
fn wishing() -> (Render, Consumer<f32>, Receiver<Event>, tempfile::TempDir) {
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

    render.out.period_us = Arc::default();

    let dir = tempfile::tempdir().unwrap();
    let track = Track {
        id: "a".into(),
        path: tone_rated(dir.path(), "a", HIRES, HIRES, 440.0),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: None,
    };
    render.mixer.handle(Command::Set(Scene {
        sources: vec![Source::new("a", track)],
        glide_s: 0.0,
        hurry: None,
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
    (render, consumer, told, dir)
}

fn drain(ring: &mut Consumer<f32>) {
    while ring.pop().is_ok() {}
}

/// The new card's ring is empty because klang changed it, not because it ran dry.
#[test]
fn a_change_of_rate_leaves_the_lead_as_short() {
    const PERIOD_US: u64 = 10_000;
    let (mut render, mut ring, _told, _files) = wishing();
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| Ok(card(HIRES));
    drain(&mut ring);
    render.render_block();
    let short = render.lead.seconds(true, PERIOD_US);

    let start = Instant::now();
    render.tune(start, &mut open);
    drain(&mut ring);
    let empty = start + Duration::from_millis(10);
    render.tune(empty, &mut open);
    assert_eq!(render.tune(empty + LATENCY, &mut open), Card::Takes);
    render.render_block();

    assert_eq!(render.lead.seconds(true, PERIOD_US), short);
}

#[test]
fn the_card_plays_out_before_it_changes() {
    let (mut render, mut ring, _told, _files) = wishing();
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
    let (mut render, _ring, _told, _files) = wishing();
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| Ok(card(HIRES));
    let start = Instant::now();

    assert_eq!(render.tune(start, &mut open), Card::PlaysOut);
    assert_eq!(render.tune(start + DRAIN_LIMIT, &mut open), Card::Takes);
    assert_eq!(render.out.rate, HIRES);
}

#[test]
fn a_rate_that_does_not_open_leaves_the_old_one() {
    let (mut render, _ring, told, _files) = wishing();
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
    let (mut render, _ring, told, _files) = wishing();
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
    let (mut render, mut ring, _told, _files) = wishing();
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
    let (mut render, _ring, _told, _files) = wishing();
    render.out.rate = HIRES;
    let kept = render.keeping_rate(wanted(Rates::Follow));
    assert_eq!(kept.rate, Some(HIRES));
    assert_eq!(render.keeping_rate(wanted(Rates::Fixed)).rate, None);
}

/// Plays `render` on as its thread does, until "a" begins; how often the card was opened.
fn until_started(render: &mut Render, ring: &mut Consumer<f32>, told: &Receiver<Event>) -> usize {
    let mut opened = 0;
    let mut now = Instant::now();
    let limit = now + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < limit, "never started");
        now += LATENCY;
        let card_takes = render.tune(now, |wanted: &Wanted, _, _: &mut Lingering| {
            opened += 1;
            Ok(card(wanted.rate.unwrap_or(RATE)))
        });
        if card_takes == Card::Takes {
            let _ = render.mixer.render(|_| {});
        }
        drain(ring);
        if told
            .try_iter()
            .any(|event| matches!(event, Event::Started { .. }))
        {
            return opened;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Another output asked for while the card plays out, paused: the wish for the old one is
/// not to open it again.
fn switched_while_playing_out(rates: Rates, offered: Offered) {
    let (mut render, mut ring, told, _files) = wishing();
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| -> Result<Output, Error> {
        panic!("opened while playing out")
    };
    assert_eq!(render.tune(Instant::now(), &mut open), Card::PlaysOut);
    render.mixer.handle(Command::Pause);

    let (producer, mut new_ring) = RingBuffer::new(RATE as usize);
    let mut producer = Some(producer);
    let mut switched = 0;
    render.switch_by(wanted(rates), |_, _| {
        switched += 1;
        let mut out = card(RATE);
        out.offered = offered.clone();
        out.ring = producer.take().expect("opened once");
        Ok(out)
    });
    drain(&mut ring);
    render.mixer.handle(Command::Resume);

    assert_eq!(switched, 1);
    assert_eq!(until_started(&mut render, &mut new_ring, &told), 0);
    assert_eq!(render.out.rate, RATE);
}

#[test]
fn a_switch_to_a_fixed_rate_calls_the_change_off() {
    let offered = Offered::exact(&[RATE, HIRES]);
    switched_while_playing_out(Rates::Fixed, offered);
}

#[test]
fn a_switch_to_an_output_without_rates_calls_the_change_off() {
    switched_while_playing_out(Rates::Follow, Offered::default());
}

/// The last period the card fetched plays after the latency of its first frame.
#[test]
fn the_cards_last_period_is_waited_for() {
    const PERIOD: Duration = Duration::from_millis(24);
    let (mut render, mut ring, _told, _files) = wishing();
    render.out.period_us = Arc::new(AtomicU64::new(PERIOD.as_micros() as u64));
    let mut open = |_: &Wanted, _: Option<Reserved>, _: &mut Lingering| Ok(card(HIRES));
    let empty = Instant::now();
    drain(&mut ring);

    assert_eq!(render.tune(empty, &mut open), Card::PlaysOut);
    assert_eq!(render.tune(empty + LATENCY, &mut open), Card::PlaysOut);
    assert_eq!(
        render.tune(empty + LATENCY + PERIOD, &mut open),
        Card::Takes
    );
}

/// A rate the card did not open at stays refused over other changes, until the output is
/// asked for again.
#[test]
fn a_refused_rate_stays_refused_until_the_output_is_asked_again() {
    const TOP: u32 = 192_000;
    let three = |rate| {
        let mut out = card(rate);
        out.offered = Offered::exact(&[RATE, HIRES, TOP]);
        out
    };
    let (mut render, _ring, _told, _files) = wishing();
    let mut open = |wanted: &Wanted, _: Option<Reserved>, _: &mut Lingering| match wanted.rate {
        Some(HIRES) => Err(Error::Device("not at this rate".into())),
        rate => Ok(three(rate.unwrap_or(RATE))),
    };

    render.change_rate(HIRES, &mut open);
    render.change_rate(TOP, &mut open);
    assert!(!render.mixer.offers(HIRES), "asked for again");
    assert!(render.mixer.offers(TOP));

    render.switch_by(wanted(Rates::Follow), |_, _| Ok(three(RATE)));
    assert!(render.mixer.offers(HIRES), "not forgotten");
}
