//! The files klang writes and reads again, held as a whole: one example each in
//! `fixtures/<version>/`, as that version writes it, with made-up contents and every field
//! on a value that is not its default.
//!
//! ```text
//!   fixtures/0.1/queue.yaml  ──read──▶  the values here   (every version, for good)
//!   the values here          ──write─▶  the same text     (the newest version)
//! ```
//!
//! **A red test means the format changed.** A renamed or removed field or word: take it
//! back, files of people already hold the old one. A new field: the old file must still read
//! (give the field its default in the expected value, 0.1 does not say it); then add the new
//! file as `fixtures/<new version>/`, point [`WRITTEN`] at it and let a new test give the
//! field a value of its own. The old folder stays as it is and is read on. Before the first
//! release the 0.1 file itself may be written anew.
//!
//! A new format costs a test here: its values, its defaults' shape, how it is read and
//! written. `window.conf` is held in `klang-ui`, klangd's note in `klang-daemon`.

use std::fmt::Debug;

use klang_dsp::settings::{
    Band, CompressorSettings, Crossfeed, EqSettings, FilterKind, LimiterSettings, UpmixMethod,
    UpmixSettings,
};
use klang_dsp::{DspSettings, Hearing, Layout};
use klang_navidrome::{
    Album, Artist, Contributor, DiscTitle, Movement, Person, Release, ReplayGain, Song,
};
use klang_radiobrowser::{Directory, Kind, Place, Station, Wire};
use serde_json::json;
use serde_norway::Value;

use super::*;
use crate::core::{Guests, Repeat};
use crate::favourites::{Favourites, KeptStation};
use crate::history::Listen;
use crate::radio_order::{RadioOrder, Shelf};
use crate::secrets::KeyStore;
use crate::serverqueue::STATE_FILE;
use crate::settings::{
    AccentFrom, AskServer, AudioMuse, Brightness, Cache, DeviceEq, Dj, DjMode, Haptik, Loudness,
    Mix, MixMode, Navidrome, Output, OutputRates, OutputSharing, Settings, Theme, Transcode,
    TransferFormat,
};

/// The version whose files klang writes now.
const WRITTEN: &str = "0.1";
/// The settings have grown since, and files have joined them: where their newest lie.
const SETTINGS_WRITTEN: &str = "0.2";

fn fixture(version: &str, name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    folder.join(version).join(name)
}

/// The name klang gives the file at `path`.
fn name_of(path: &Path) -> String {
    path.file_name().unwrap().to_str().unwrap().into()
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|why| panic!("{}: {why}", path.display()))
}

/// The file of `version` reads as `expected`. From a copy: a reader may set a file aside.
fn reads<T: PartialEq + Debug>(version: &str, name: &str, expected: &T, read: impl Fn(&Path) -> T) {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join(name);
    std::fs::write(&copy, text(&fixture(version, name))).unwrap();

    assert_eq!(&read(&copy), expected, "{version}/{name} reads differently");
}

/// Where `file` leaves out a name of `default` or says no more than it does. A list in
/// `default` holds one entry: the defaults of each of its entries.
fn unsaid(file: &Value, default: &Value, at: &str, found: &mut Vec<String>) {
    match (file, default) {
        (Value::Mapping(file), Value::Mapping(default)) => {
            for (name, default) in default {
                let at = format!("{at}.{}", name.as_str().unwrap_or("?"));
                match file.get(name) {
                    Some(value) => unsaid(value, default, &at, found),
                    None => found.push(format!("{at}: missing")),
                }
            }
        }
        (Value::Sequence(file), Value::Sequence(default)) if !file.is_empty() => {
            let Some(entry) = default.first() else {
                return;
            };
            for value in file {
                unsaid(value, entry, &format!("{at}[]"), found);
            }
        }
        _ if file == default => found.push(format!("{at}: the default")),
        _ => {}
    }
}

/// The newest file of `name`, of `version`: says `expected`, every field of it, and is what
/// klang writes.
fn holds<T: PartialEq + Debug>(
    version: &str,
    name: &str,
    expected: T,
    default: &impl Serialize,
    read: impl Fn(&Path) -> T,
    write: impl Fn(&T, &Path),
) {
    reads(version, name, &expected, read);

    let fixed = text(&fixture(version, name));
    let dir = tempfile::tempdir().unwrap();
    let written = dir.path().join(name);
    write(&expected, &written);
    assert_eq!(text(&written), fixed, "klang writes {name} differently");

    let mut found = Vec::new();
    let default = serde_norway::to_value(default).unwrap();
    let file = serde_norway::from_str(&fixed).unwrap();
    unsaid(&file, &default, "", &mut found);
    assert!(
        found.is_empty(),
        "{version}/{name} holds too little: {found:?}"
    );
}

fn settings() -> Settings {
    let mut settings = Settings::default();
    settings.navidrome = Navidrome {
        url: "http://music.example:4533".into(),
        user: "mira".into(),
        plain_login: "http://music.example:4533".into(),
        password_of: "mira@http://old.example:4533".into(),
        password: String::new(),
    };
    settings.audiomuse = AudioMuse {
        url: "http://muse.example:8000".into(),
        token_of: "@http://old.example:8000".into(),
        token: String::new(),
    };
    settings.output = Output {
        device: Some("alsa:hw:CARD=Studio".into()),
        layout: Layout::Surround51,
        volume: 0.35,
        heard: 0.5,
        sharing: OutputSharing::Exclusive,
        rates: OutputRates::Fixed,
    };
    settings.loudness = Loudness::Album;
    settings.dsp = dsp();
    settings.mix = Mix {
        mode: MixMode::Crossfade,
        crossfade_s: 9.5,
        audiomuse: AskServer::Never,
        style: serde_json::from_value(json!({
            "sweep-hz": 800.0, "mid-dip-db": -9.0, "mid-dip": "outgoing", "high-swap": "off",
            "phrases": "ignore", "bars": 16, "key-rule": "match",
        }))
        .unwrap(),
    };
    settings.haptik = Haptik {
        url: "ws://toys.example:12345".into(),
        prefs: serde_json::from_value(json!({
            "active": false, "master": 0.8, "follow": "beat",
            "devices": {"Demo Toy": {"on": false, "device-cap": 0.4, "follow": "low"}},
        }))
        .unwrap(),
    };
    settings.cache = Cache { audio_gb: 12.5 };
    settings.transcode = Transcode {
        format: TransferFormat::Opus,
        kbps: 160,
    };
    settings.notify = false;
    settings.ambience = false;
    settings.theme = Theme {
        style: "own".into(),
        brightness: Brightness::Light,
        accent: "violet".into(),
        tone: "cool".into(),
        from: AccentFrom::Cover,
        scheme: "nord".into(),
    };
    settings.dj = Dj::Often;
    settings.dj_mode = DjMode::SameTime;
    settings.tempo_button = true;
    settings.time_left = true;
    settings.tap_plays_one = true;
    settings.radio_browser = true;
    settings.opra = true;
    settings.eq_profile = Some("Example Audio Studio 400 · Anna Muster".into());
    settings.eq_per_device = false;
    settings.device_eqs = [(HEADSET.to_string(), headset())].into();
    settings.eq_device = Some(HEADSET.into());
    settings.eq_left = Some(HEADSET.into());
    settings
}

const HEADSET: &str = "sink:alsa_output.usb-Example_Headset-00.analog-stereo:analog-output";

fn headset() -> DeviceEq {
    DeviceEq {
        preamp_db: -6.0,
        eq: dsp().eq,
        profile: Some("Example Audio Buds · Ben Beispiel".into()),
    }
}

/// What 0.1 did not say reads as the default.
#[test]
fn settings_file_of_0_1() {
    let mut expected = settings();
    expected.time_left = false;
    expected.tap_plays_one = false;
    expected.opra = false;
    expected.eq_profile = None;
    expected.theme.scheme.clear();
    expected.navidrome.password_of.clear();
    expected.audiomuse.token_of.clear();
    expected.eq_per_device = true;
    expected.device_eqs.clear();
    expected.eq_device = None;
    expected.eq_left = None;
    let name = name_of(&crate::settings::path());
    reads("0.1", &name, &expected, read_settings);
}

fn dsp() -> DspSettings {
    let band = Band {
        kind: FilterKind::LowShelf,
        hz: 120.0,
        gain_db: 3.5,
        q: 0.7,
    };
    DspSettings {
        preamp_db: -4.5,
        eq: EqSettings {
            enabled: true,
            bands: vec![band],
        },
        compressor: CompressorSettings {
            enabled: true,
            threshold_db: -30.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 300.0,
            makeup_db: 4.0,
        },
        width: 1.4,
        crossfeed: Crossfeed::Medium,
        hearing: Hearing::Headphones,
        upmix: UpmixSettings {
            layout: Layout::Quad,
            method: UpmixMethod::Matrix,
            center: 0.55,
            surround_db: -6.0,
            surround_delay_ms: 18.0,
            lfe_hz: 90.0,
            lfe_db: -2.0,
        },
        limiter: LimiterSettings {
            enabled: false,
            ceiling_db: -2.0,
            release_ms: 120.0,
        },
    }
}

/// The defaults, with an entry in each list and map.
fn plain_settings() -> Settings {
    let mut settings = Settings::default();
    settings.dsp.eq.bands = vec![Band {
        kind: Default::default(),
        hz: 0.0,
        gain_db: 0.0,
        q: 0.0,
    }];
    settings.haptik.prefs = serde_json::from_value(json!({"devices": {"Demo Toy": {}}})).unwrap();
    let band = settings.dsp.eq.bands.clone();
    let mut plain = DeviceEq::default();
    plain.eq.bands = band;
    settings.device_eqs.insert(HEADSET.into(), plain);
    settings
}

fn read_settings(path: &Path) -> Settings {
    Settings::load(path, KeyStore::Memory).unwrap()
}

#[test]
fn settings_file() {
    holds(
        SETTINGS_WRITTEN,
        &name_of(&crate::settings::path()),
        settings(),
        &plain_settings(),
        read_settings,
        |settings, path| settings.clone().save(path, KeyStore::Memory).unwrap(),
    );
}

fn person(id: &str, name: &str) -> Person {
    Person {
        id: id.into(),
        name: name.into(),
    }
}

fn song() -> Song {
    Song {
        id: "so-1".into(),
        title: "Nachtzug nach Norden".into(),
        artist: "Die Laternen".into(),
        album: "Gleis Sieben".into(),
        album_id: "al-1".into(),
        duration_s: 241,
        suffix: "flac".into(),
        bit_rate: Some(912),
        sampling_rate: Some(96000),
        bit_depth: Some(24),
        channels: Some(2),
        track: Some(3),
        disc: Some(2),
        year: Some(1987),
        genre: Some("Dream Pop".into()),
        genres: vec!["Dream Pop".into(), "Ambient".into()],
        artists: vec![person("ar-1", "Die Laternen")],
        album_artists: vec![person("ar-2", "Verschiedene")],
        contributors: vec![Contributor {
            role: "performer".into(),
            sub_role: Some("Cello".into()),
            person: person("ar-3", "Juno Falk"),
        }],
        works: vec!["Nachtstücke".into()],
        movements: vec![Movement {
            name: "Andante".into(),
            number: Some(2),
            count: Some(4),
        }],
        bpm: Some(92),
        play_count: 7,
        played: Some("2026-11-02T21:14:00Z".into()),
        starred: true,
        rating: 4,
        gain: Some(ReplayGain {
            track_db: Some(-7.3),
            album_db: Some(-6.8),
            track_peak: Some(0.98),
            album_peak: Some(0.99),
        }),
        cover: Some("al-1_cover".into()),
    }
}

fn plain_song() -> Song {
    Song {
        artists: vec![Person::default()],
        album_artists: vec![Person::default()],
        contributors: vec![Contributor::default()],
        movements: vec![Movement::default()],
        gain: Some(ReplayGain::default()),
        ..Song::default()
    }
}

fn queue() -> Kept {
    Kept {
        at: Some(1),
        position_s: 63.5,
        alike: vec![2],
        // Its type is the queue's own business.
        invited: vec![serde_norway::from_str("{ at: 1, why: long-ago }").unwrap()],
        guests: Guests::Welcome,
        refused: vec!["so-9".into()],
        next: vec![2],
        by: serde_norway::from_str("person").unwrap(),
        repeat: Repeat::All,
        first: Some(1),
        ended: true,
        counted: true,
        from: Some("sofa".into()),
        changed: Some(1_793_650_000),
        songs: vec![song()],
    }
}

fn plain_queue() -> Kept {
    Kept {
        invited: vec![serde_norway::from_str("{ at: 0, why: other }").unwrap()],
        from: Some(String::new()),
        changed: Some(0),
        songs: vec![plain_song()],
        ..Kept::default()
    }
}

#[test]
fn queue_file() {
    holds(
        WRITTEN,
        &name_of(&path()),
        queue(),
        &plain_queue(),
        |path| read::<Kept>(path).unwrap(),
        |queue, path| write(path, queue).unwrap(),
    );
}

#[test]
fn begun_file() {
    holds(
        WRITTEN,
        BEGUN_FILE,
        vec![queue()],
        &[plain_queue()],
        |path| read::<Vec<Kept>>(path).unwrap(),
        |begun, path| write(path, begun).unwrap(),
    );
}

#[test]
fn later_file() {
    let noted = |album_id: &str, day| Noted {
        album_id: album_id.into(),
        day,
    };
    holds(
        WRITTEN,
        LATER_FILE,
        vec![noted("al-1", 20800), noted("al-2", 20790)],
        &[noted("", 0)],
        read_list,
        |list, path| write_list(path, list).unwrap(),
    );
}

#[test]
fn history_file() {
    let listen = Listen {
        year: 2026,
        album_id: "al-1".into(),
        seconds: 188.5,
        song_id: Some("so-1".into()),
        artist: Some("Die Laternen".into()),
        at: Some(1_793_650_000),
        radio: true,
    };
    let plain = Listen {
        year: 0,
        album_id: String::new(),
        seconds: 0.0,
        song_id: Some(String::new()),
        artist: Some(String::new()),
        at: Some(0),
        radio: false,
    };
    holds(
        SETTINGS_WRITTEN,
        &name_of(&crate::history::path()),
        vec![
            listen.clone(),
            Listen {
                album_id: "al-2".into(),
                ..listen
            },
        ],
        &[plain],
        |path| crate::history::read(path).unwrap(),
        // As klang writes it: one entry added after the other.
        |log, path| {
            for listen in log {
                crate::history::append(path, listen.clone());
            }
        },
    );
}

/// 0.1 did not say which songs a radio chose.
#[test]
fn history_file_of_0_1() {
    let listen = |album_id: &str| Listen {
        year: 2026,
        album_id: album_id.into(),
        seconds: 188.5,
        song_id: Some("so-1".into()),
        artist: Some("Die Laternen".into()),
        at: Some(1_793_650_000),
        radio: false,
    };
    let name = name_of(&crate::history::path());
    reads(
        WRITTEN,
        &name,
        &vec![listen("al-1"), listen("al-2")],
        |path| crate::history::read(path).unwrap(),
    );
}

#[test]
fn serverqueue_file() {
    let state = State {
        saved: Some(1_793_650_000_000),
        seen: Some(1_793_640_000_000),
    };
    let plain = State {
        saved: Some(0),
        seen: Some(0),
    };
    holds(
        WRITTEN,
        STATE_FILE,
        state,
        &plain,
        read_state,
        |state, path| write_state(path, state),
    );
}

/// The one file held as the YAML it is: written by keeping a station, read by listing them.
#[test]
fn stations_file() {
    let name = crate::favourites::FILE;
    let read = |path: &Path| {
        let kept = Favourites::open(path.into()).kept();
        let values = |kept: KeptStation| {
            let ids: Vec<String> = kept.ids().map(str::to_string).collect();
            let place = (kept.place_id, kept.place, kept.place_german);
            (ids, kept.name, place, kept.country)
        };
        kept.into_iter().map(values).collect::<Vec<_>>()
    };
    let expected = vec![(
        vec!["st-1".into(), "st-2".into()],
        "Hafenfunk".to_string(),
        (
            "town/DE/Nordhafen@53.55,9.99".to_string(),
            "Northport".to_string(),
            Some("Nordhafen".to_string()),
        ),
        "DE".to_string(),
    )];
    reads(WRITTEN, name, &expected, read);

    let station = Station {
        id: "st-1".into(),
        also: vec!["st-2".into()],
        name: "Hafenfunk".into(),
        url: "https://radio.invalid/s".into(),
        wire: Wire::Secure,
        codec: "MP3".into(),
        bitrate: 128,
        tags: String::new(),
        country: "DE".into(),
        popularity: 1,
        place: 0,
    };
    let place = Place {
        id: "town/DE/Nordhafen@53.55,9.99".into(),
        kind: Kind::Town,
        name: "Northport".into(),
        german: Some("Nordhafen".into()),
        country: "DE".into(),
        lat: 53.55,
        lon: 9.99,
        stations: vec![0],
    };
    let mut list = Directory::default();
    list.places.push(place);
    list.stations.push(station.clone());

    let dir = tempfile::tempdir().unwrap();
    let written = dir.path().join(name);
    let kept = Favourites::open(written.clone());
    kept.keep(&station, &list).unwrap();
    assert_eq!(text(&written), text(&fixture(WRITTEN, name)));
}

/// New since 0.1: the person's order of the internet radios.
#[test]
fn the_radio_order_file() {
    let name = crate::radio_order::FILE;
    let dir = tempfile::tempdir().unwrap();
    let written = dir.path().join(name);
    let order = RadioOrder::open(written.clone());

    order.set(Shelf::Server, &["rd-2".into()]).unwrap();
    order.set(Shelf::Kept, &["st-1".into()]).unwrap();
    assert_eq!(text(&written), text(&fixture(SETTINGS_WRITTEN, name)));

    let read = |path: &Path| {
        let mut ids = ["rd-1", "rd-2"];
        RadioOrder::open(path.into()).sort(Shelf::Server, &mut ids, |id| id);
        ids.to_vec()
    };
    reads(SETTINGS_WRITTEN, name, &vec!["rd-2", "rd-1"], read);
}

/// Where klang keeps them: renamed, it starts without them and says nothing.
#[test]
fn the_files_stay_where_0_1_puts_them() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let folder = |set: &str, fallback: &str| {
        let set = std::env::var_os(set).map(PathBuf::from);
        let set = set.filter(|set| set.is_absolute());
        set.unwrap_or_else(|| home.join(fallback))
    };
    let config = folder("XDG_CONFIG_HOME", ".config");
    let data = folder("XDG_DATA_HOME", ".local/share");

    assert_eq!(crate::settings::path(), config.join("klang/settings.yaml"));
    assert_eq!(crate::history::path(), data.join("klang/history.yaml"));
    assert_eq!(path(), data.join("klang/queue.yaml"));
    let beside = [BEGUN_FILE, LATER_FILE, STATE_FILE];
    assert_eq!(beside, ["begun.yaml", "later.yaml", "serverqueue.yaml"]);
    assert_eq!(crate::favourites::FILE, "stations.yaml");

    // window.conf names the folder of a downloaded preset collection.
    assert_eq!(crate::presets::preset_home(), data.join("klang/milkdrop"));
    let folder = crate::presets::preset_folder(Path::new("/c"));
    assert_eq!(folder, Path::new("/c/presets"));
}

/// Each choice of a file, `?` in its place, and every word klang writes there.
type Choices = [(&'static str, &'static str)];

const LAYOUTS: &str = "stereo stereo21 quad surround51 surround71";

const SETTINGS_WORDS: &Choices = &[
    ("loudness: ?", "off track album smart"),
    ("output: { layout: ? }", LAYOUTS),
    ("output: { sharing: ? }", "shared exclusive"),
    ("output: { rates: ? }", "follow fixed"),
    ("dsp: { crossfeed: ? }", "off light medium strong"),
    ("dsp: { hearing: ? }", "speakers headphones"),
    ("dsp: { upmix: { layout: ? } }", LAYOUTS),
    ("dsp: { upmix: { method: ? } }", "matrix spectral"),
    (
        "dsp: { eq: { bands: [{ kind: ?, hz: 100.0, gain-db: 0.0, q: 1.0 }] } }",
        "peak low-shelf high-shelf low-pass high-pass notch",
    ),
    ("mix: { mode: ? }", "gapless crossfade smart"),
    ("mix: { audiomuse: ? }", "ask never"),
    ("mix: { style: { mid-dip: ? } }", "incoming outgoing"),
    ("mix: { style: { high-swap: ? } }", "on off"),
    ("mix: { style: { phrases: ? } }", "follow ignore"),
    ("mix: { style: { bars: ? } }", "auto"),
    ("mix: { style: { key-rule: ? } }", "ignore match"),
    ("transcode: { format: ? }", "original opus mp3"),
    ("haptics: { prefs: { follow: ? } }", "level low beat"),
    ("dj: ?", "off rare sometimes often"),
    (
        "dj-mode: ?",
        "discover similar same-artist same-time bridge mood",
    ),
    ("theme: { brightness: ? }", "dark light"),
    ("theme: { from: ? }", "chosen cover"),
];

const QUEUE_WORDS: &Choices = &[
    ("guests: ?", "never welcome"),
    ("by: ?", "mode person"),
    ("repeat: ?", "off one all"),
    (
        "invited: [{ at: 0, why: ? }]",
        "never-heard long-ago loved often similar same-artist same-time bridge mood other",
    ),
];

/// Whether `whole` says all that `part` does.
fn says(whole: &Value, part: &Value) -> bool {
    match (part, whole) {
        (Value::Mapping(part), _) => part
            .iter()
            .all(|(name, part)| whole.get(name).is_some_and(|whole| says(whole, part))),
        (Value::Sequence(part), Value::Sequence(whole)) => {
            part.len() == whole.len() && part.iter().zip(whole).all(|(p, w)| says(w, p))
        }
        _ => part == whole,
    }
}

/// Every word of `choices` that does not come out again as it went in.
fn lost<T: Serialize + DeserializeOwned>(choices: &Choices) -> Vec<String> {
    let lines = choices.iter().flat_map(|(line, words)| {
        let words = words.split_whitespace();
        words.map(move |word| line.replace('?', word))
    });
    lines
        .filter(|line| {
            let read: T = serde_norway::from_str(line).unwrap();
            let written = serde_norway::to_value(&read).unwrap();
            !says(&written, &serde_norway::from_str(line).unwrap())
        })
        .collect()
}

/// The examples hold one word of each choice; here are all of them. A renamed one would be
/// read as the default without a sound.
#[test]
fn every_word_of_a_choice_stays() {
    assert_eq!(lost::<Settings>(SETTINGS_WORDS), Vec::<String>::new());
    assert_eq!(lost::<Kept>(QUEUE_WORDS), Vec::<String>::new());
}

/// The names klang searches in, new in 0.2 (`namelist.rs`).
const NAMES_WRITTEN: &str = "0.2";

fn album() -> Album {
    Album {
        id: "al-1".into(),
        name: "Gleis Sieben".into(),
        artist: "Die Laternen".into(),
        artist_id: "ar-1".into(),
        year: Some(1987),
        genre: Some("Dream Pop".into()),
        song_count: 9,
        duration_s: 2210,
        play_count: 12,
        played: Some("2026-11-02T21:14:00Z".into()),
        starred: true,
        rating: 5,
        cover: Some("al-1_cover".into()),
        release: Release {
            version: "Deluxe".into(),
            types: vec!["Album".into()],
            labels: vec!["Hafenton".into()],
            original_year: Some(1986),
            year: Some(1987),
            disc_titles: vec![DiscTitle {
                disc: 2,
                title: "Demos".into(),
            }],
            genres: vec!["Dream Pop".into()],
            moods: vec!["Still".into()],
            compilation: true,
        },
    }
}

fn artist() -> Artist {
    Artist {
        id: "ar-1".into(),
        name: "Die Laternen".into(),
        album_count: 4,
        cover: Some("ar-1_cover".into()),
        starred: true,
        rating: 3,
    }
}

#[test]
fn the_names_file() {
    use crate::namelist::{Kept as NamesKept, Names};

    let kept = NamesKept {
        fetched_s: 1_793_650_000,
        song_count: Some(9),
        songs: vec![song()],
        albums: vec![album()],
        artists: vec![artist()],
    };
    let dir = tempfile::tempdir().unwrap();
    let names = || {
        Names::new(
            dir.path(),
            Some("http://music.example:4533\nmira".to_string()),
        )
    };
    let written = dir.path().join("names-1.yaml");

    // The file of 0.2 reads as this, record for record.
    let fixed = text(&fixture(NAMES_WRITTEN, "names-1.yaml"));
    std::fs::write(&written, &fixed).unwrap();
    assert_eq!(names().read_back().as_ref(), Some(&kept));

    // And klang writes the same, whatever the order within a record.
    names().write(&kept);
    let now = text(&written);
    let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    assert_eq!(value(&now), value(&fixed), "klang writes {now}");

    let album = Album {
        release: Release {
            disc_titles: vec![DiscTitle::default()],
            ..Release::default()
        },
        ..Album::default()
    };
    let default = json!({
        "owner": 0, "fetched-s": 0, "song-count": 0,
        "songs": [plain_song()], "albums": [album], "artists": [Artist::default()],
    });
    let mut found = Vec::new();
    let default = serde_norway::to_value(default).unwrap();
    let file = serde_norway::from_str(&fixed).unwrap();
    unsaid(&file, &default, "", &mut found);
    assert!(found.is_empty(), "the example holds too little: {found:?}");
}
