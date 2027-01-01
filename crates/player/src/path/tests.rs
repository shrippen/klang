use klang_engine::Held;

use super::*;

const RATE: u32 = 44_100;

fn file(samples: Samples) -> FileFormat {
    FileFormat {
        codec: "FLAC",
        samples,
        channels: STEREO,
        rate: RATE,
    }
}

/// What changes nothing: a 16-bit FLAC alone on a 32-bit card at its rate, all neutral.
struct Case {
    origin: Origin,
    signal: Signal,
    song: Song,
    delivery: Delivery,
    dsp: DspSettings,
    volume: f32,
    hush: f32,
    layout: Layout,
    output: Opened,
}

impl Case {
    fn neutral() -> Case {
        Case {
            origin: Origin::Song,
            signal: Signal {
                file: file(Samples::Int(16)),
                rate: RATE,
                between: false,
                level: 1.0,
                correction: 1.0,
                joined: false,
                room: false,
                stretched: false,
                pitched: false,
                limited: false,
            },
            song: Song {
                suffix: "flac".into(),
                bit_depth: Some(16),
                sampling_rate: Some(RATE),
                channels: Some(2),
                ..Song::default()
            },
            delivery: Delivery::Original,
            dsp: DspSettings::default(),
            volume: 1.0,
            hush: 1.0,
            layout: Layout::Stereo,
            output: Opened {
                id: "alsa:front:CARD=USB,DEV=0".into(),
                held: Held::Asked,
                sharing: Sharing::Exclusive,
                rate: RATE,
                format: Format::I32,
            },
        }
    }

    fn changes(&self) -> Vec<Change> {
        self.path().changes
    }

    fn path(&self) -> SoundPath {
        let facts = Facts {
            origin: self.origin,
            signal: self.signal,
            song: Some(&self.song),
            delivery: self.delivery,
            dsp: &self.dsp,
            volume: self.volume,
            hush: self.hush,
            layout: self.layout,
            output: &self.output,
        };
        sound_path(&facts)
    }

    /// A lossless file of `samples`, listed without a word on its format.
    fn holding(samples: Samples) -> Case {
        let mut case = Case::neutral();
        case.signal.file = file(samples);
        case.song = Song::default();
        case
    }
}

#[test]
fn a_neutral_way_changes_nothing() {
    assert_eq!(Case::neutral().changes(), []);
    for format in [Format::F32, Format::I24] {
        let mut case = Case::neutral();
        case.output.format = format;
        assert_eq!(case.changes(), [], "{format:?}");
    }
}

/// One thing off neutral, and the reason it gives.
type Off = (fn(&mut Case), Change);

#[test]
fn every_step_off_neutral_is_named() {
    let off: [Off; 25] = [
        (|c| c.signal.rate = 48_000, Change::Resampled),
        (|c| c.output.rate = 48_000, Change::Resampled),
        (|c| c.signal.between = true, Change::Interpolated),
        (|c| c.signal.stretched = true, Change::Tempo),
        (|c| c.signal.pitched = true, Change::Pitch),
        (|c| c.signal.joined = true, Change::Mixing),
        (|c| c.signal.correction = 0.5, Change::ReplayGain),
        (|c| c.signal.level = 0.999, Change::Fading),
        (|c| c.dsp.preamp_db = -0.5, Change::Preamp),
        (
            |c| {
                c.dsp.eq.enabled = true;
                c.dsp.eq.bands.push(klang_dsp::settings::Band {
                    kind: klang_dsp::settings::FilterKind::Peak,
                    hz: 100.0,
                    gain_db: 1.0,
                    q: 1.0,
                });
            },
            Change::Equalizer,
        ),
        (|c| c.dsp.width = 1.1, Change::Width),
        (
            |c| {
                c.dsp.hearing = klang_dsp::Hearing::Headphones;
                c.dsp.crossfeed = Crossfeed::Light;
            },
            Change::Crossfeed,
        ),
        (|c| c.signal.room = true, Change::Room),
        (|c| c.dsp.compressor.enabled = true, Change::Compressor),
        (
            |c| c.dsp.magic.variant = Some(klang_dsp::magic::Variant::Hall),
            Change::Magic,
        ),
        (|c| c.layout = Layout::Surround51, Change::Upmix),
        (|c| c.signal.limited = true, Change::Limiter),
        (|c| c.volume = 0.99, Change::Volume),
        (|c| c.hush = 0.5, Change::SleepTimer),
        (|c| c.output.sharing = Sharing::Shared, Change::Shared),
        (|c| c.output.format = Format::I16, Change::Dither),
        (|c| c.signal.file.channels = 1, Change::Channels),
        (|c| c.signal.file.channels = 6, Change::Channels),
        (|c| c.origin = Origin::Mode, Change::Mode),
        (
            |c| {
                c.delivery = Delivery::Transcoded {
                    codec: Codec::Opus,
                    max_kbps: 128,
                };
            },
            Change::Transcoded,
        ),
    ];
    for (turn, expected) in off {
        let mut case = Case::neutral();
        // A mono file is listed as one.
        case.song.channels = None;
        turn(&mut case);
        assert_eq!(case.changes(), [expected]);
    }
}

#[test]
fn an_equalizer_without_bands_is_none() {
    let mut case = Case::neutral();
    case.dsp.eq.enabled = true;
    assert_eq!(case.changes(), []);
}

#[test]
fn what_the_mix_or_the_card_cannot_hold_is_named() {
    assert_eq!(Case::holding(Samples::Int(24)).changes(), []);
    assert_eq!(
        Case::holding(Samples::Int(32)).changes(),
        [Change::Precision]
    );
    assert_eq!(
        Case::holding(Samples::Float(32)).changes(),
        [Change::Rounded]
    );
    assert_eq!(
        Case::holding(Samples::Float(64)).changes(),
        [Change::Precision, Change::Rounded]
    );
    assert_eq!(Case::holding(Samples::Unknown).changes(), [Change::Unknown]);

    let mut case = Case::holding(Samples::Float(32));
    case.output.format = Format::F32;
    assert_eq!(case.changes(), []);
}

#[test]
fn a_lossy_file_is_unchanged_from_its_decoder_on() {
    let mut case = Case::neutral();
    case.signal.file = FileFormat {
        codec: "MP3",
        samples: Samples::Lossy,
        ..file(Samples::Lossy)
    };
    case.song.suffix = "mp3".into();
    case.song.bit_depth = None;
    assert_eq!(case.changes(), []);
}

/// The server converts though klang asked for the file as stored.
#[test]
fn another_file_than_listed_counts_as_converted() {
    let others: [fn(&mut Case); 4] = [
        |c| {
            c.signal.file.codec = "MP3";
            c.signal.file.samples = Samples::Lossy;
        },
        |c| c.song.bit_depth = Some(24),
        |c| c.song.sampling_rate = Some(96_000),
        |c| c.song.channels = Some(6),
    ];
    for turn in others {
        let mut case = Case::neutral();
        turn(&mut case);
        assert!(case.changes().contains(&Change::Transcoded));
    }

    // Nothing listed, nothing to compare: a station, or plain Subsonic.
    let mut case = Case::neutral();
    case.origin = Origin::Radio;
    case.song.sampling_rate = Some(96_000);
    assert_eq!(case.changes(), []);
}

#[test]
fn the_path_says_what_the_curve_is_made_up_for() {
    let mut case = Case::neutral();
    case.dsp.headphone_curve.preamp_db = -6.0;
    case.dsp.headphone_curve.filters.enabled = true;
    // On speakers the curve is not heard.
    assert_eq!(case.path().curve_makeup, 0.0);

    case.dsp.hearing = klang_dsp::Hearing::Headphones;
    assert!((case.path().curve_makeup - 6.0).abs() < 0.01);
}

#[test]
fn on_speakers_no_crossfeed_is_named() {
    let mut case = Case::neutral();
    case.dsp.crossfeed = Crossfeed::Strong;
    assert_eq!(case.changes(), []);
}

/// The speakers in the room replace the crossfeed.
#[test]
fn in_the_room_no_crossfeed_is_named() {
    let mut case = Case::neutral();
    case.signal.room = true;
    case.dsp.hearing = klang_dsp::Hearing::Headphones;
    case.dsp.crossfeed = Crossfeed::Strong;
    assert_eq!(case.changes(), [Change::Room]);
}

/// In the chain's order: the room, then Klangzauber.
#[test]
fn a_followed_head_and_klangzauber_are_both_named() {
    let mut case = Case::neutral();
    case.signal.room = true;
    case.dsp.magic = klang_dsp::MagicSettings {
        variant: Some(klang_dsp::magic::Variant::Hall),
        hall: 1.0,
        ..klang_dsp::MagicSettings::default()
    };
    assert_eq!(case.changes(), [Change::Room, Change::Magic]);
}
