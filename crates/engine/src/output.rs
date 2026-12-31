//! The sound card: a cpal stream whose callback only copies from a ring.
//!
//! ```text
//!  Shared:    ring (f32) ─▶ callback ─▶ sound server ─▶ card
//!  Exclusive: reserve ─▶ ring (f32) ─▶ callback, to the card's format ─▶ card
//! ```

mod convert;
mod exclusive;
mod linger;
mod sinks;

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::Sender;
use klang_dsp::Layout;
use rtrb::{Consumer, Producer, RingBuffer};

use crate::rates::Offered;
use crate::reserve::Reserved;
use crate::{Error, Event, Loss, Rates, Sharing};
pub(crate) use linger::Lingering;
pub use sinks::{Sink, SinkNews, SinkWatch};

/// The id of the system's default device: the sound server decides where it plays.
pub const DEFAULT_OUTPUT: &str = "alsa:default";

/// Seconds of rendered audio the ring can hold; the render thread keeps it fuller than
/// [`crate::render`]'s target only briefly.
const RING_S: f32 = 0.5;

/// An output a person can choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    /// cpal's `host:device` id, what [`crate::Config::device`] takes.
    pub id: String,
    pub name: String,
    pub is_default: bool,
    /// Most channels it offers.
    pub channels: u16,
    /// Its card can be opened alone ([`Sharing::Exclusive`]).
    pub alone: bool,
}

/// Frames per second while no device is open.
const CLOSED_RATE: u32 = 48_000;

/// Channels assumed of a device that does not tell.
const STEREO: u16 = 2;

/// Every output of the default host.
pub fn devices() -> Vec<OutputDevice> {
    let host = cpal::default_host();
    let default = host
        .default_output_device()
        .and_then(|device| device.id().ok())
        .map(|id| id.to_string());
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };

    let mut listed: Vec<OutputDevice> = devices
        .filter_map(|device| {
            let id = device.id().ok()?.to_string();
            let name = device
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_else(|_| id.clone());
            let offered = device.supported_output_configs();
            let channels = most(offered.map(|all| all.map(|c| c.channels())))?;
            Some(OutputDevice {
                is_default: default.as_deref() == Some(id.as_str()),
                id,
                name,
                channels,
                alone: false,
            })
        })
        .collect();

    // Judged once the list is whole: a card needs its `front:` device in it.
    let ids: Vec<String> = listed.iter().map(|one| one.id.clone()).collect();
    for one in &mut listed {
        one.alone = exclusive::can_alone(&one.id, &ids);
    }
    listed
}

/// The most channels of what a device offers; none: it is no output.
fn most(offered: Result<impl Iterator<Item = u16>, cpal::Error>) -> Option<u16> {
    match offered {
        Ok(channels) => Some(channels.max().unwrap_or(STEREO)),
        // Such as the card klang itself plays on directly.
        Err(e) if e.kind() == cpal::ErrorKind::DeviceBusy => Some(STEREO),
        Err(_) => None,
    }
}

/// The output that is open, as [`crate::Status`] tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// As [`OutputDevice::id`].
    pub id: String,
    pub held: Held,
    /// Whether the card is open alone.
    pub sharing: Sharing,
    /// Frames per second the device runs at.
    pub rate: u32,
    /// What the device takes.
    pub format: Format,
}

/// The samples an output takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    F32,
    I32,
    /// 24 bits in 32.
    I24,
    I16,
}

/// Whether the open output is the one asked for, or stands in for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Asked,
    Fallback,
}

/// `opened`, playing on since the one asked for did not open; asking for none takes any.
pub(crate) fn held(asked: Option<&str>, opened: &str) -> Held {
    match asked {
        Some(asked) if asked != opened => Held::Fallback,
        _ => Held::Asked,
    }
}

/// The output asked for; the device may offer less (see [`open`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wanted {
    /// cpal's `host:device` id; none: the system's default.
    pub(crate) device: Option<String>,
    pub(crate) sharing: Sharing,
    pub(crate) rates: Rates,
    /// The rate a card open alone is asked for; none: its usual one.
    pub(crate) rate: Option<u32>,
    pub(crate) layout: Layout,
}

/// An open output: the render thread writes into `ring`.
pub(crate) struct Output {
    /// Kept alive; dropping it stops the sound. None once closed.
    stream: Option<cpal::Stream>,
    /// The card is ours while this lives. Declared after `stream`, so dropped after it.
    reserved: Option<Reserved>,
    pub(crate) ring: Producer<f32>,
    pub(crate) rate: u32,
    /// The rates the card could be opened at instead; none while shared.
    pub(crate) offered: Offered,
    pub(crate) layout: Layout,
    /// Microseconds from a callback to its samples reaching the speaker.
    pub(crate) latency_us: Arc<AtomicU64>,
    /// Microseconds of audio the last callback took.
    pub(crate) period_us: Arc<AtomicU64>,
    /// Which device this is. None once closed.
    pub(crate) opened: Option<Opened>,
    /// The device is gone: the stream is dead.
    lost: Arc<AtomicBool>,
}

impl Output {
    /// No device: nothing is rendered until one is asked for and opens.
    pub(crate) fn closed(layout: Layout) -> Output {
        // No room in the ring, so nothing is rendered into it.
        let (ring, _) = RingBuffer::new(0);
        Output {
            stream: None,
            reserved: None,
            ring,
            rate: CLOSED_RATE,
            offered: Offered::default(),
            layout,
            latency_us: Arc::default(),
            period_us: Arc::default(),
            opened: None,
            lost: Arc::default(),
        }
    }

    /// The device that still plays.
    pub(crate) fn opened(&self) -> Option<&Opened> {
        let opened = self.opened.as_ref();
        opened.filter(|_| !self.lost.load(Ordering::Relaxed))
    }

    /// A reservation of a bus of the test's own, without an exclusive device.
    #[cfg(test)]
    pub(crate) fn hold(&mut self, reserved: Reserved) {
        self.reserved = Some(reserved);
    }

    /// Whether another program waits for the card: close it then.
    pub(crate) fn asked_back(&self) -> bool {
        self.reserved.as_ref().is_some_and(Reserved::asked_back)
    }

    /// Lets the device go: some can be opened only once. The reservation is handed out:
    /// dropped, it is given up; the next output on the same card keeps it.
    pub(crate) fn close(&mut self) -> Option<Reserved> {
        self.stream = None;
        self.opened = None;
        self.offered = Offered::default();
        self.reserved.take()
    }
}

/// Whether two ids name the same sound card.
pub(crate) fn same_card(a: &str, b: &str) -> bool {
    exclusive::same_card(a, b)
}

/// `kept` is what [`Output::close`] left of the output before.
pub(crate) fn open(
    wanted: &Wanted,
    kept: Option<Reserved>,
    lingering: &mut Lingering,
    events: Sender<Event>,
) -> Result<Output, Error> {
    match wanted.sharing {
        Sharing::Shared => {
            exclusive::hand_back(kept, lingering);
            open_shared(wanted, events).map_err(listed_none)
        }
        Sharing::Exclusive => exclusive::open(wanted, kept, lingering, events),
    }
}

/// Where no output is listed at all, that is why, whatever the default said.
fn listed_none(error: Error) -> Error {
    if devices().is_empty() {
        return Error::NoDevice;
    }
    error
}

fn open_shared(wanted: &Wanted, events: Sender<Event>) -> Result<Output, Error> {
    let (device, held) = find(wanted.device.as_deref())?;
    let config = pick_config(&device, wanted.layout)?;
    let layout = Layout::for_channels(config.channels as usize);
    let config = cpal::StreamConfig {
        channels: layout.channels() as u16,
        ..config
    };
    let opened = Opened {
        id: device.id().map(|id| id.to_string()).unwrap_or_default(),
        held,
        sharing: Sharing::Shared,
        rate: config.sample_rate,
        format: Format::F32,
    };
    let plan = Plan {
        device,
        config,
        layout,
        opened,
    };
    start(&plan, events).map_err(|e| Error::Device(e.to_string()))
}

/// What [`start`] opens.
struct Plan {
    device: cpal::Device,
    config: cpal::StreamConfig,
    layout: Layout,
    opened: Opened,
}

/// Opens the stream of `plan` and starts it.
fn start(plan: &Plan, events: Sender<Event>) -> Result<Output, cpal::Error> {
    let Plan {
        device,
        config,
        layout,
        opened,
    } = plan;
    let frames = (config.sample_rate as f32 * RING_S) as usize;
    let (ring, consumer) = RingBuffer::new(frames * layout.channels());
    let latency_us = Arc::new(AtomicU64::new(0));
    let period_us = Arc::new(AtomicU64::new(0));

    let lost = Arc::new(AtomicBool::new(false));
    let feed = Feed {
        ring: consumer,
        latency_us: latency_us.clone(),
        period_us: period_us.clone(),
        lost: lost.clone(),
        events,
    };
    let stream = match opened.format {
        Format::F32 => build(device, config, feed, |sample| sample),
        Format::I32 => build(device, config, feed, convert::to_i32),
        Format::I24 => build(device, config, feed, convert::to_i24),
        Format::I16 => {
            let mut dither = convert::Dither::new();
            build(device, config, feed, move |sample| dither.dithered(sample))
        }
    }?;
    stream.play()?;

    log::info!(
        "output: {} Hz, {:?}, {:?}, {:?}",
        config.sample_rate,
        layout,
        opened.format,
        opened.sharing
    );
    Ok(Output {
        stream: Some(stream),
        reserved: None,
        ring,
        rate: config.sample_rate,
        offered: Offered::default(),
        layout: *layout,
        latency_us,
        period_us,
        opened: Some(opened.clone()),
        lost,
    })
}

/// The device asked for, else the default and that it stands in.
fn find(id: Option<&str>) -> Result<(cpal::Device, Held), Error> {
    let host = cpal::default_host();
    if let Some(chosen) = id.and_then(|id| named(&host, id)) {
        return Ok((chosen, Held::Asked));
    }

    let held = match id {
        Some(_) => Held::Fallback,
        None => Held::Asked,
    };
    if held == Held::Fallback {
        log::warn!("output device not found, using the default");
    }
    let default = host.default_output_device().ok_or(Error::NoDevice)?;
    Ok((default, held))
}

/// By the id as listed: cpal completes an id before it looks (`,DEV=0`) and then misses
/// `alsa:sysdefault:CARD=…`. Its own way finds short forms (`alsa:hw:1,0`).
fn named(host: &cpal::Host, id: &str) -> Option<cpal::Device> {
    let id = cpal::DeviceId::from_str(id).ok()?;
    let listed = host
        .devices()
        .ok()?
        .find(|device| device.id().is_ok_and(|own| own == id));
    listed.or_else(|| host.device_by_id(&id))
}

/// The device's own rate, with the wanted channel count if it offers it in f32, else its default.
fn pick_config(device: &cpal::Device, wanted: Layout) -> Result<cpal::StreamConfig, Error> {
    let default = device
        .default_output_config()
        .map_err(|e| Error::Device(e.to_string()))?;
    let rate = default.sample_rate();
    let want = wanted.channels() as u16;

    let offered = device
        .supported_output_configs()
        .map_err(|e| Error::Device(e.to_string()))?
        .any(|range| {
            range.channels() == want
                && range.sample_format() == cpal::SampleFormat::F32
                && (range.min_sample_rate()..=range.max_sample_rate()).contains(&rate)
        });
    if !offered && want != default.channels() {
        log::warn!(
            "the device does not offer {want} channels; using {}",
            default.channels()
        );
    }

    let channels = if offered { want } else { default.channels() };
    Ok(cpal::StreamConfig {
        channels,
        sample_rate: rate,
        buffer_size: cpal::BufferSize::Default,
    })
}

const MICROS_PER_S: u64 = 1_000_000;

/// What a stream's callbacks hold.
struct Feed {
    ring: Consumer<f32>,
    latency_us: Arc<AtomicU64>,
    period_us: Arc<AtomicU64>,
    /// Set and told of when the device vanished.
    lost: Arc<AtomicBool>,
    events: Sender<Event>,
}

/// A stream taking `T`, each sample of the ring turned into it by `to`.
fn build<T: cpal::SizedSample>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    feed: Feed,
    mut to: impl FnMut(f32) -> T + Send + 'static,
) -> Result<cpal::Stream, cpal::Error> {
    let Feed {
        mut ring,
        latency_us,
        period_us,
        lost,
        events,
    } = feed;
    // Samples per second.
    let pace = u64::from(config.sample_rate) * u64::from(config.channels);
    let data = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        let stamps = info.timestamp();
        if let Some(ahead) = stamps.playback.checked_duration_since(stamps.callback) {
            latency_us.store(ahead.as_micros() as u64, Ordering::Relaxed);
        }

        period_us.store(out.len() as u64 * MICROS_PER_S / pace, Ordering::Relaxed);

        // An empty ring plays silence: paused, or the render thread fell behind.
        for sample in out.iter_mut() {
            *sample = to(ring.pop().unwrap_or(0.0));
        }
    };
    // Only a vanished device ends the stream; an xrun is logged and played through.
    let error = move |err: cpal::Error| {
        if err.kind() != cpal::ErrorKind::DeviceNotAvailable {
            log::warn!("output: {err}");
            return;
        }
        lost.store(true, Ordering::Relaxed);
        let _ = events.send(Event::DeviceLost {
            why: err.to_string(),
            cause: Loss::Gone,
        });
    };

    device.build_output_stream(*config, data, error, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_device_is_still_one() {
        use cpal::{Error, ErrorKind};
        let none = |kind| Err::<std::vec::IntoIter<u16>, _>(Error::from(kind));

        assert_eq!(most(Ok([2, 6].into_iter())), Some(6));
        assert_eq!(most(none(ErrorKind::DeviceBusy)), Some(STEREO));
        assert_eq!(most(none(ErrorKind::DeviceNotAvailable)), None);
    }

    /// The tests play into `alsa:null`. Were it not found, `find` would take the default
    /// output: the real speakers. Looks the device up only; opens no stream.
    #[test]
    fn the_silent_test_device_is_found() {
        const SILENT: &str = "alsa:null";
        let (device, _) = find(Some(SILENT)).expect("an output");
        assert_eq!(device.id().unwrap().to_string(), SILENT);
    }

    #[test]
    fn another_device_than_the_asked_one_is_the_fallback() {
        let opened = "alsa:default";
        assert_eq!(held(Some("alsa:gone"), opened), Held::Fallback);
        assert_eq!(held(Some(opened), opened), Held::Asked);
        assert_eq!(held(None, opened), Held::Asked);
    }

    /// What the list offers is found again under its own id (cpal alone misses
    /// `alsa:sysdefault:CARD=…`).
    /// Looks devices up only; opens no stream.
    #[test]
    fn every_listed_device_finds_itself() {
        let host = cpal::default_host();
        for device in host.devices().expect("a list") {
            let id = device.id().unwrap().to_string();
            let (found, held) = find(Some(&id)).expect("an output");
            assert_eq!((found.id().unwrap().to_string(), held), (id, Held::Asked));
        }
        let (_, held) = find(Some("alsa:gone")).expect("an output");
        assert_eq!(held, Held::Fallback);
    }

    /// What cpal picks on `alsa:null`.
    const NULL_RATE: u32 = 48_000;

    #[test]
    fn a_lost_output_is_not_open() {
        let (events, _heard) = crossbeam_channel::unbounded();
        let wanted = Wanted {
            device: Some("alsa:null".to_string()),
            sharing: Sharing::Shared,
            rates: Rates::Fixed,
            rate: None,
            layout: Layout::Stereo,
        };
        let out =
            open(&wanted, None, &mut Lingering::default(), events).expect("the silent device");
        assert!(out.opened().is_some());
        out.lost.store(true, Ordering::Relaxed);
        assert_eq!(out.opened(), None);
    }

    /// Opens the silent device only.
    #[test]
    fn the_engine_says_which_output_is_open() {
        let silent = "alsa:null".to_string();
        let config = crate::Config {
            device: Some(silent.clone()),
            ..crate::Config::default()
        };
        let engine = crate::Engine::start(config).expect("the silent device");
        let asked = Opened {
            id: silent,
            held: Held::Asked,
            sharing: Sharing::Shared,
            rate: NULL_RATE,
            format: Format::F32,
        };
        assert_eq!(engine.status().output, Some(asked));
    }
}
