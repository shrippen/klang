//! A card alone: its `front:` device, reserved first, in the best format it takes.
//!
//! ```text
//!  "alsa:sysdefault:CARD=USB" ─▶ card 2 "USB" ─▶ reserve Audio2 ─▶ "alsa:front:CARD=USB,DEV=0"
//! ```

use std::path::Path;
use std::time::{Duration, Instant};

use cpal::traits::DeviceTrait;
use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfigRange as Offer};
use crossbeam_channel::Sender;
use klang_dsp::Layout;

use super::{Format, Held, Lingering, Opened, Output, Plan, Wanted, named, start};
use crate::rates::Offered;
use crate::reserve::Reserved;
use crate::{Denied, Error, Event, Sharing};

pub(super) const ASOUND: &str = "/proc/asound";
/// What klang renders at, where the card can.
const RATE: u32 = 48_000;
const STEREO: u16 = 2;
/// The buffer of a card open alone. Levels follow it: they wait for the device's latency.
const BUFFER_MS: u32 = 48;
/// Periods in cpal's ALSA buffer.
const PERIODS: u32 = 2;
/// The longest a sound server that gave the card up takes to close it (seen: 0.1 s).
const CLOSING: Duration = Duration::from_secs(1);
const RETRY: Duration = Duration::from_millis(20);
/// What a sound server needs to look at a card it got back (seen: 0.4 s).
const SETTLE: Duration = Duration::from_millis(700);
/// Best first.
const FORMATS: [(SampleFormat, Format); 4] = [
    (SampleFormat::F32, Format::F32),
    (SampleFormat::I32, Format::I32),
    (SampleFormat::I24, Format::I24),
    (SampleFormat::I16, Format::I16),
];
/// The plugins whose `DEV` is the card's PCM device, besides `surround…`.
const PLUGINS: [&str; 5] = ["front", "hw", "plughw", "sysdefault", "default"];

/// A sound card's output, as an id names it.
#[derive(Debug, PartialEq, Eq)]
struct Card {
    number: u32,
    /// ALSA's short name, e.g. `USB`.
    name: String,
    device: u32,
}

impl Card {
    /// The device that reaches the hardware unconverted.
    fn front(&self) -> String {
        format!("alsa:front:CARD={},DEV={}", self.name, self.device)
    }
}

/// Opens the card of the chosen device alone, or says why not. `kept` is the reservation
/// of the output before.
pub(super) fn open(
    wanted: &Wanted,
    kept: Option<Reserved>,
    lingering: &mut Lingering,
    events: Sender<Event>,
) -> Result<Output, Error> {
    let asked = wanted.device.as_deref();
    let Some((id, card)) = asked.and_then(|id| Some((id, card_of(id, Path::new(ASOUND))?))) else {
        hand_back(kept, lingering);
        return Err(Error::NotExclusive(Denied::NoCard));
    };
    // Looked up first: whoever plays on a card without one is not interrupted for nothing.
    let Some(device) = named(&cpal::default_host(), &card.front()) else {
        hand_back(kept, lingering);
        return Err(Error::NotExclusive(Denied::NoCard));
    };
    // The sound server holds the card until it is asked to let go.
    let reserved = match still_ours(kept, card.number, lingering) {
        Some(ours) => Some(ours),
        None => Reserved::take(card.number).map_err(|_| Error::NotExclusive(Denied::Reserved))?,
    };

    match alone(wanted, id, device, &events) {
        Ok(mut out) => {
            out.reserved = reserved;
            Ok(out)
        }
        Err(error) => {
            hand_back(reserved, lingering);
            Err(error)
        }
    }
}

/// Opens the card's `front:` device, once it is reserved.
fn alone(
    wanted: &Wanted,
    id: &str,
    device: cpal::Device,
    events: &Sender<Event>,
) -> Result<Output, Error> {
    let offers: Vec<Offer> = patient(CLOSING, || device.supported_output_configs())
        .map_err(denied)?
        .collect();
    let channels = wanted.layout.channels() as u16;
    let (config, format) =
        choose(&offers, channels, wanted.rate.unwrap_or(RATE)).ok_or_else(|| {
            Error::Device("it offers no channel count or format klang can play".into())
        })?;

    let offered = rates_of(&offers, config.channels, format);
    let plan = Plan {
        layout: Layout::for_channels(config.channels as usize),
        opened: Opened {
            // The chosen one, as listed: the settings compare with it.
            id: id.to_string(),
            held: Held::Asked,
            sharing: Sharing::Exclusive,
            rate: config.sample_rate,
            format,
        },
        device,
        config,
    };
    let mut out = patient(CLOSING, || start(&plan, events.clone())).map_err(denied)?;
    out.offered = offered;
    Ok(out)
}

/// The rates a card offers with `channels` in `format`.
fn rates_of(offers: &[Offer], channels: u16, format: Format) -> Offered {
    let ranges = offers.iter().filter(|offer| {
        offer.channels() == channels && FORMATS.contains(&(offer.sample_format(), format))
    });
    Offered::ranges(
        ranges
            .map(|offer| (offer.min_sample_rate(), offer.max_sample_rate()))
            .collect(),
    )
}

/// Whether the card `id` names can be had alone: its `front:` device is `listed` too.
/// Reads `asound` only: nothing is opened or asked for.
pub(super) fn can_alone(id: &str, listed: &[String]) -> bool {
    has_front(id, listed, Path::new(ASOUND))
}

fn has_front(id: &str, listed: &[String], asound: &Path) -> bool {
    card_of(id, asound).is_some_and(|card| listed.contains(&card.front()))
}

pub(super) fn same_card(a: &str, b: &str) -> bool {
    share_card(a, b, Path::new(ASOUND))
}

fn share_card(a: &str, b: &str, asound: &Path) -> bool {
    let number = |id| card_of(id, asound).map(|card| card.number);
    number(a).is_some_and(|a| number(b) == Some(a))
}

/// `open` again while the card is busy: the sound server says yes before it has closed it.
fn patient<T>(
    limit: Duration,
    mut open: impl FnMut() -> Result<T, cpal::Error>,
) -> Result<T, cpal::Error> {
    let start = Instant::now();
    loop {
        match open() {
            Err(error)
                if error.kind() == cpal::ErrorKind::DeviceBusy && start.elapsed() < limit =>
            {
                std::thread::sleep(RETRY);
            }
            done => return done,
        }
    }
}

/// What is ours of `card` already: the reservation of the output before, or one held back.
/// Another card's is handed back.
pub(super) fn still_ours(
    kept: Option<Reserved>,
    card: u32,
    lingering: &mut Lingering,
) -> Option<Reserved> {
    let (ours, other) = match kept {
        Some(kept) if kept.card() == card && !kept.asked_back() => (Some(kept), None),
        kept => (None, kept),
    };
    hand_back(other, lingering);
    ours.or_else(|| lingering.take(card))
}

/// Gives a card back and waits until the sound server has looked at it: opened by us
/// meanwhile, the server finds it broken and puts it on another profile. A card another
/// program has open stays ours until it is free ([`Lingering`]); nobody waits for that.
pub(super) fn hand_back(kept: Option<Reserved>, lingering: &mut Lingering) {
    let Some(kept) = kept else {
        return;
    };
    if lingering.busy(kept.card()) {
        lingering.keep(kept);
        return;
    }
    drop(kept);
    std::thread::sleep(SETTLE);
}

fn denied(error: cpal::Error) -> Error {
    match error.kind() {
        cpal::ErrorKind::DeviceBusy => Error::NotExclusive(Denied::Busy),
        _ => Error::Device(error.to_string()),
    }
}

/// The card behind a device id, looked up in `asound` (`/proc/asound`).
fn card_of(id: &str, asound: &Path) -> Option<Card> {
    let (card, device) = card_args(id)?;
    let (number, name) = look_up(card, asound)?;
    Some(Card {
        number,
        name,
        device,
    })
}

/// `CARD` and `DEV` of an id whose plugin reaches a card's PCM devices.
fn card_args(id: &str) -> Option<(&str, u32)> {
    let (plugin, args) = id.strip_prefix("alsa:")?.split_once(':')?;
    if !PLUGINS.contains(&plugin) && !plugin.starts_with("surround") {
        return None;
    }

    let mut card = None;
    let mut device = 0;
    for arg in args.split(',') {
        match arg.split_once('=')? {
            ("CARD", value) => card = Some(value),
            ("DEV", value) => device = value.parse().ok()?,
            _ => {}
        }
    }
    Some((card?, device))
}

/// Number and name of a card given by either.
fn look_up(card: &str, asound: &Path) -> Option<(u32, String)> {
    // Never a path out of `asound`.
    if card.contains(['/', '.']) {
        return None;
    }

    if let Ok(number) = card.parse::<u32>() {
        let name = std::fs::read_to_string(asound.join(format!("card{number}/id"))).ok()?;
        return Some((number, name.trim().to_string()));
    }
    let link = std::fs::read_link(asound.join(card)).ok()?;
    let number = link.to_str()?.strip_prefix("card")?.parse().ok()?;
    Some((number, card.to_string()))
}

/// Of what a card offers: `channels` if it can, the best format, the rate nearest `rate`.
fn choose(offers: &[Offer], channels: u16, rate: u32) -> Option<(cpal::StreamConfig, Format)> {
    // The ring holds what a layout has: another count would run at a wrong speed.
    let fills =
        |&count: &u16| Layout::for_channels(usize::from(count)).channels() == usize::from(count);
    let has = |count| offers.iter().any(|offer| offer.channels() == count);
    let channels = [channels, STEREO]
        .into_iter()
        .find(|&count| has(count))
        .or_else(|| offers.iter().map(Offer::channels).filter(fills).min())?;
    let fits =
        |offer: &&Offer, sample| offer.channels() == channels && offer.sample_format() == sample;
    let (sample, format) = FORMATS
        .into_iter()
        .find(|&(sample, _)| offers.iter().any(|offer| fits(&offer, sample)))?;

    let rate = nearest_rate(offers.iter().filter(|offer| fits(offer, sample)), rate)?;
    let offer = offers.iter().find(|offer| {
        fits(offer, sample) && (offer.min_sample_rate()..=offer.max_sample_rate()).contains(&rate)
    })?;
    let config = cpal::StreamConfig {
        channels,
        sample_rate: rate,
        buffer_size: period(offer.buffer_size(), rate),
    };
    Some((config, format))
}

/// The period to ask cpal for, so that the buffer holds [`BUFFER_MS`], within what the card
/// offers. On ALSA, cpal takes `Fixed(n)` as a period of n frames and a buffer of
/// [`PERIODS`] such; its own default on a card is about 10 ms, which underran under load.
fn period(offered: &SupportedBufferSize, rate: u32) -> cpal::BufferSize {
    let SupportedBufferSize::Range { min, max } = *offered else {
        return cpal::BufferSize::Default;
    };
    cpal::BufferSize::Fixed((rate * BUFFER_MS / 1000 / PERIODS).clamp(min, max))
}

/// The offered rate nearest `want`; of two as near, the higher.
fn nearest_rate<'a>(offers: impl Iterator<Item = &'a Offer>, want: u32) -> Option<u32> {
    offers
        .map(|offer| want.clamp(offer.min_sample_rate(), offer.max_sample_rate()))
        .min_by_key(|&rate| (rate.abs_diff(want), u32::MAX - rate))
}

#[cfg(test)]
mod tests;
