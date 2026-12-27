use std::path::PathBuf;

use cpal::{SampleFormat, SupportedBufferSize};
use klang_dsp::Layout;

use super::*;
use crate::reserve::tests::{Bus, CARD};
use crate::{Denied, Rates, Sharing};

/// `/proc/asound` of a machine with one USB card as number 2.
fn asound(test: &str) -> PathBuf {
    let dir = crate::testwav::dir(test);
    std::fs::create_dir_all(dir.join("card2")).unwrap();
    std::fs::write(dir.join("card2/id"), "USB\n").unwrap();
    let _ = std::os::unix::fs::symlink("card2", dir.join("USB"));
    dir
}

#[test]
fn an_id_names_its_card() {
    let asound = asound("card");
    let of = |id| card_of(id, &asound);
    let card = |device| {
        Some(Card {
            number: 2,
            name: "USB".into(),
            device,
        })
    };

    assert_eq!(of("alsa:front:CARD=USB,DEV=0"), card(0));
    assert_eq!(of("alsa:sysdefault:CARD=USB"), card(0));
    assert_eq!(of("alsa:surround51:CARD=USB,DEV=1"), card(1));
    // cpal lists hardware by number.
    assert_eq!(of("alsa:hw:CARD=2,DEV=0"), card(0));
    assert_eq!(of("alsa:plughw:CARD=2,DEV=3"), card(3));
    let _ = std::fs::remove_dir_all(asound);
}

#[test]
fn a_card_can_be_had_alone_where_its_front_is_listed() {
    let asound = asound("can");
    let listed: Vec<String> = [
        "alsa:front:CARD=USB,DEV=0",
        "alsa:sysdefault:CARD=USB",
        "alsa:hw:CARD=2,DEV=0",
        "alsa:surround51:CARD=USB,DEV=1",
        "alsa:pipewire",
    ]
    .map(String::from)
    .to_vec();
    let can = |id| has_front(id, &listed, &asound);

    assert!(can("alsa:front:CARD=USB,DEV=0"));
    assert!(can("alsa:sysdefault:CARD=USB"));
    assert!(can("alsa:hw:CARD=2,DEV=0"));
    // Its own PCM has no `front:` in the list.
    assert!(!can("alsa:surround51:CARD=USB,DEV=1"));
    assert!(!can("alsa:pipewire"));
    assert!(!can("alsa:null"));
    let _ = std::fs::remove_dir_all(asound);
}

#[test]
fn ids_of_one_card_are_told_from_others() {
    let asound = asound("same");
    let same = |a, b| share_card(a, b, &asound);
    assert!(same("alsa:front:CARD=USB,DEV=0", "alsa:hw:CARD=2,DEV=0"));
    assert!(!same("alsa:front:CARD=USB,DEV=0", "alsa:pipewire"));
    assert!(!same("alsa:pipewire", "alsa:default"));
    let _ = std::fs::remove_dir_all(asound);
}

#[test]
fn what_is_no_card_of_its_own_names_none() {
    let asound = asound("no-card");
    for id in [
        "alsa:default",
        "alsa:pipewire",
        "alsa:pulse",
        "alsa:null",
        "alsa:hw:1,0",
        "alsa:front:CARD=Gone,DEV=0",
        "alsa:hw:CARD=7,DEV=0",
        "alsa:front:CARD=../USB,DEV=0",
        "alsa:front:CARD=USB,DEV=x",
        // Their DEV counts other things, and `front:` is another socket.
        "alsa:hdmi:CARD=USB,DEV=0",
        "alsa:iec958:CARD=USB,DEV=0",
        "jack:front:CARD=USB",
    ] {
        assert_eq!(card_of(id, &asound), None, "{id}");
    }
    let _ = std::fs::remove_dir_all(asound);
}

#[test]
fn the_card_is_opened_by_its_front_device() {
    let card = Card {
        number: 2,
        name: "USB".into(),
        device: 1,
    };
    assert_eq!(card.front(), "alsa:front:CARD=USB,DEV=1");
}

/// Nothing is looked for, reserved or opened.
#[test]
fn no_chosen_card_is_a_reason() {
    for device in [None, Some("alsa:default"), Some("alsa:pipewire")] {
        let wanted = Wanted {
            device: device.map(String::from),
            sharing: Sharing::Exclusive,
            rates: Rates::Fixed,
            rate: None,
            layout: Layout::Stereo,
        };
        let (events, _heard) = crossbeam_channel::unbounded();
        let error = open(&wanted, None, &mut nowhere(), events).err();
        assert_eq!(error, Some(Error::NotExclusive(Denied::NoCard)));
    }
}

fn offer(channels: u16, format: SampleFormat, min: u32, max: u32) -> Offer {
    Offer::new(channels, min, max, SupportedBufferSize::Unknown, format)
}

fn chosen(offers: &[Offer], channels: u16) -> Option<(u16, u32, Format)> {
    let (config, format) = choose(offers, channels, 48_000)?;
    Some((config.channels, config.sample_rate, format))
}

#[test]
fn the_best_offered_format_is_taken() {
    let all = [
        SampleFormat::I16,
        SampleFormat::I24,
        SampleFormat::I32,
        SampleFormat::F32,
    ]
    .map(|format| offer(2, format, 44_100, 192_000));
    let best = [Format::I16, Format::I24, Format::I32, Format::F32];
    for (count, format) in best.into_iter().enumerate() {
        let offers = &all[..=count];
        assert_eq!(chosen(offers, 2), Some((2, 48_000, format)));
    }
}

#[test]
fn the_nearest_rate_stands_in_for_48_khz() {
    let fixed = |rate| offer(2, SampleFormat::I32, rate, rate);

    let above = [fixed(44_100), fixed(96_000)];
    assert_eq!(chosen(&above, 2), Some((2, 44_100, Format::I32)));
    let higher = [fixed(88_200), fixed(96_000)];
    assert_eq!(chosen(&higher, 2), Some((2, 88_200, Format::I32)));
    let range = [offer(2, SampleFormat::I32, 8_000, 32_000)];
    assert_eq!(chosen(&range, 2), Some((2, 32_000, Format::I32)));
}

#[test]
fn channels_the_card_lacks_fall_back_to_stereo() {
    let offers = [
        offer(2, SampleFormat::I32, 48_000, 48_000),
        offer(4, SampleFormat::I32, 48_000, 48_000),
    ];
    assert_eq!(chosen(&offers, 4), Some((4, 48_000, Format::I32)));
    assert_eq!(chosen(&offers, 6), Some((2, 48_000, Format::I32)));
    let only_eight = [offer(8, SampleFormat::I32, 48_000, 48_000)];
    assert_eq!(chosen(&only_eight, 2), Some((8, 48_000, Format::I32)));
}

/// The ring holds a layout's channels: a stream of another count would run at a wrong speed.
#[test]
fn channels_no_layout_has_are_not_taken() {
    let only = |channels| [offer(channels, SampleFormat::I32, 48_000, 48_000)];
    assert_eq!(chosen(&only(1), 2), None);
    assert_eq!(chosen(&only(10), 2), None);

    let one_and_eight = [only(1), only(8)].concat();
    assert_eq!(chosen(&one_and_eight, 2), Some((8, 48_000, Format::I32)));
}

#[test]
fn a_format_klang_cannot_play_is_none() {
    let offers = [offer(2, SampleFormat::U8, 48_000, 48_000)];
    assert_eq!(chosen(&offers, 2), None);
}

fn busy() -> cpal::Error {
    cpal::ErrorKind::DeviceBusy.into()
}

/// PipeWire gives the reservation up first and closes the card a moment later.
#[test]
fn a_card_still_closing_is_opened_again() {
    let mut tries = 0;
    let opened = patient(Duration::from_secs(5), || {
        tries += 1;
        if tries < 3 { Err(busy()) } else { Ok(tries) }
    });
    assert_eq!(opened.ok(), Some(3));
}

#[test]
fn a_card_that_stays_busy_is_given_up() {
    let opened = patient(Duration::from_millis(60), || Err::<(), _>(busy()));
    assert_eq!(opened.unwrap_err().kind(), cpal::ErrorKind::DeviceBusy);
}

#[test]
fn another_failure_is_not_waited_out() {
    let mut tries = 0;
    let opened = patient(Duration::from_secs(5), || {
        tries += 1;
        Err::<(), _>(cpal::ErrorKind::UnsupportedConfig.into())
    });
    assert!(opened.is_err());
    assert_eq!(tries, 1);
}

/// Another rate on the same card: the sound server must not grab it in between.
#[test]
fn the_same_card_stays_reserved() {
    let bus = Bus::start("same-card");
    let first = bus.take().unwrap().expect("a bus");
    assert!(still_ours(Some(first), CARD, &mut nowhere()).is_some());

    let first = bus.take().unwrap().expect("a bus");
    assert!(still_ours(Some(first), CARD + 1, &mut nowhere()).is_none());
}

/// cpal takes `Fixed(n)` as a period of `n` and a buffer of two: 48 ms of it.
#[test]
fn the_buffer_holds_about_48_ms_at_any_rate() {
    let wide = SupportedBufferSize::Range {
        min: 16,
        max: 65_536,
    };
    for (rate, frames) in [
        (44_100, 1058),
        (48_000, 1152),
        (96_000, 2304),
        (192_000, 4608),
    ] {
        assert_eq!(
            period(&wide, rate),
            cpal::BufferSize::Fixed(frames),
            "{rate}"
        );
    }
}

#[test]
fn the_buffer_stays_within_what_the_card_offers() {
    let of = |min, max| period(&SupportedBufferSize::Range { min, max }, 48_000);
    assert_eq!(of(16, 512), cpal::BufferSize::Fixed(512));
    assert_eq!(of(2048, 4096), cpal::BufferSize::Fixed(2048));
    assert_eq!(
        period(&SupportedBufferSize::Unknown, 48_000),
        cpal::BufferSize::Default
    );
}

#[test]
fn only_the_rates_of_the_chosen_channels_and_format_are_offered() {
    let offers = [
        offer(2, SampleFormat::I32, 44_100, 44_100),
        offer(2, SampleFormat::I32, 96_000, 192_000),
        offer(2, SampleFormat::I16, 48_000, 48_000),
        offer(8, SampleFormat::I32, 88_200, 88_200),
    ];
    let offered = rates_of(&offers, 2, Format::I32);
    for (rate, has) in [
        (44_100, true),
        (176_400, true),
        (48_000, false),
        (88_200, false),
    ] {
        assert_eq!(offered.has(rate), has, "{rate}");
    }
}

/// No card of the machine is looked at: every one reads as free.
fn nowhere() -> Lingering {
    Lingering::over("/nonexistent/klang-asound".into())
}
