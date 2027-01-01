//! Every setting that acts while a song plays, changed one after another on the real
//! player and the silent device: the song goes on where it is. Runs in real time.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use klang_dsp::settings::Crossfeed;
use klang_dsp::{Hearing, Layout};
use klang_player::{
    AskServer, Dj, DjMode, Event, Library, Loudness, MixMode, OutputRates, OutputSharing, Pause,
    Player, ReplayGain, Settings, SettingsCell, Silence, Song, Start, Tempo, TransferFormat,
};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
/// The device this plays into: nobody hears it.
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(60);
/// How long the player runs after each change.
const HOLD: Duration = Duration::from_millis(600);
/// How far the position may be from where the clock puts it: status ticks and a busy
/// machine. A song begun anew is seconds off.
const SLACK_S: f64 = 0.35;

type Change = (&'static str, fn(&mut Settings));

/// Each one on top of those before.
const CHANGES: &[Change] = &[
    ("loudness off", |s| s.loudness = Loudness::Off),
    ("loudness album", |s| s.loudness = Loudness::Album),
    ("loudness track", |s| s.loudness = Loudness::Track),
    ("loudness smart", |s| s.loudness = Loudness::Smart),
    ("volume", |s| s.output.volume = 0.3),
    ("preamp", |s| s.dsp.preamp_db = -6.0),
    ("eq", |s| s.dsp.eq.enabled = true),
    ("headphone curve", |s| {
        s.dsp.headphone_curve.filters.enabled = true
    }),
    ("compressor", |s| s.dsp.compressor.enabled = true),
    ("width", |s| s.dsp.width = 1.6),
    ("crossfeed", |s| s.dsp.crossfeed = Crossfeed::Strong),
    ("hearing", |s| s.dsp.hearing = Hearing::Headphones),
    ("upmix", |s| s.dsp.upmix.layout = Layout::Surround51),
    ("limiter", |s| s.dsp.limiter.enabled = false),
    ("layout", |s| s.output.layout = Layout::Surround51),
    ("rates", |s| s.output.rates = OutputRates::Fixed),
    ("sharing", |s| s.output.sharing = OutputSharing::Exclusive),
    ("mix mode", |s| s.mix.mode = MixMode::Crossfade),
    ("crossfade", |s| s.mix.crossfade_s = 3.0),
    ("mix server", |s| s.mix.audiomuse = AskServer::Never),
    ("transcode", |s| s.transcode.format = TransferFormat::Opus),
    ("cache", |s| s.cache.audio_gb = 1.0),
    ("notify", |s| s.notify = false),
    ("ambience", |s| s.ambience = false),
    ("theme", |s| s.theme.accent = "violet".into()),
    ("dj", |s| s.dj = Dj::Often),
    ("dj mode", |s| s.dj_mode = DjMode::Similar),
    ("tempo button on", |s| s.tempo_button = true),
    ("tempo button off", |s| s.tempo_button = false),
    ("haptik", |s| s.haptik.prefs = Default::default()),
    ("server address", |s| {
        s.audiomuse.url = "http://other.lan".into()
    }),
];

/// The position, once the player runs on from it.
fn position(player: &Player) -> f64 {
    player.status().position_s
}

fn wait(player: &Player, heard: impl Fn(&Player) -> bool) {
    let end = Instant::now() + PATIENCE;
    while !heard(player) {
        assert!(Instant::now() < end, "the player never got there");
        sleep(Duration::from_millis(50));
    }
}

#[test]
fn no_setting_begins_the_song_anew() {
    assert!(
        klang_player::devices().iter().any(|d| d.id == SILENT),
        "no {SILENT} device: this would be heard"
    );
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(Path::new(WORLD), dir.path()).unwrap();
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    settings.output.volume = 1.0;
    let cell = SettingsCell::new(settings.clone());
    let player = Player::with_library(cell, library, dir.path().to_path_buf()).unwrap();

    let mut songs: Vec<Song> = player.library().random(20).unwrap();
    songs.sort_by_key(|song| std::cmp::Reverse(song.duration_s));
    songs.truncate(2);
    for song in &mut songs {
        song.gain = Some(ReplayGain {
            track_db: Some(-8.0),
            album_db: Some(-3.0),
            ..ReplayGain::default()
        });
    }
    let id = songs[0].id.clone();
    player.play_list(songs, 0, Box::new(Silence), Start::Cut, Pause::Keep);
    wait(&player, |player| position(player) > 1.0);
    while player.events().try_recv().is_ok() {}

    let mut wrong = Vec::new();
    for (name, change) in CHANGES {
        let (before, from) = (position(&player), Instant::now());
        change(&mut settings);
        player.set(settings.clone());
        sleep(HOLD);

        let went = position(&player) - before;
        let wanted = from.elapsed().as_secs_f64();
        let playing = player.status().song.map(|song| song.id);
        if (went - wanted).abs() > SLACK_S || playing.as_ref() != Some(&id) {
            wrong.push(format!("{name}: {went:.2} of {wanted:.2} s"));
        }
        for event in player.events().try_iter() {
            if matches!(event, Event::Playing(_) | Event::Failed { .. }) {
                wrong.push(format!("{name}: {event:?}"));
            }
        }
    }

    // The tempo itself: another pace from where the song is, not from its start.
    settings.tempo_button = true;
    player.set(settings.clone());
    let before = position(&player);
    player.set_tempo(Tempo::of(125));
    sleep(HOLD);
    let went = position(&player) - before;
    if went < HOLD.as_secs_f64() - SLACK_S {
        wrong.push(format!("tempo: {went:.2} s"));
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}
