//! Scenes: the real player on the demo library and a silent device, driven the way the modes
//! drive it, checked by what is heard. Each scene is a path a review found broken once.
//!
//! ```text
//!   scene ──commands──▶ Player ──▶ worker ──▶ Engine ──▶ alsa:null
//!     ▲                                                     │
//!     └──────── status (song, voices, levels), events ◀─────┘
//! ```
//!
//! Runs in real time (the engine renders at the speed it plays): a scene takes seconds.

use std::path::Path;
use std::time::{Duration, Instant};

use klang_dsp::Layout;
use klang_player::{
    Change, Edit, Ending, Event, Format, Guests, Held, Library, Made, Opened, Origin, Part, Pause,
    Place, Player, Repeat, Settings, SettingsCell, Sharing, Silence, Sleep, Song, Spot, Start,
    Station, Status, Strip, TransferFormat,
};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");

/// Long enough for a download (a demo render), a deck to open and a fade to settle, on a
/// busy machine too: only a failing test waits it out.
const PATIENCE: Duration = Duration::from_secs(60);

/// The device scenes play into: nobody hears them.
const SILENT: &str = "alsa:null";

/// A voice counts as heard above this level.
const HEARD: f32 = 0.05;
/// Seconds into a song that show it really plays.
const MOVED_S: f64 = 0.5;

/// The player of one scene, with its own cache.
struct Stage {
    player: Player,
    events: Vec<Event>,
    dir: tempfile::TempDir,
}

impl Stage {
    fn new() -> Stage {
        let dir = tempfile::tempdir().unwrap();

        // Silent or not at all: without the null device the engine would fall back to a
        // real one.
        let silent = klang_player::devices()
            .iter()
            .any(|device| device.id == SILENT);
        assert!(silent, "no {SILENT} device: scenes would be heard");

        Stage {
            player: Stage::open(dir.path()),
            events: Vec::new(),
            dir,
        }
    }

    /// Opens another player on the same folder; the old one closes as it is replaced.
    fn reopen(&mut self) {
        self.player = Stage::open(self.dir.path());
    }

    fn open(dir: &Path) -> Player {
        let library = Library::demo(Path::new(WORLD), dir).unwrap();
        let mut settings = Settings::default();
        // Silent: nobody hears a test run.
        settings.output.device = Some(SILENT.to_string());
        settings.output.volume = 1.0;
        Player::with_library(SettingsCell::new(settings), library, dir.to_path_buf()).unwrap()
    }

    fn songs(&self, n: usize) -> Vec<Song> {
        self.player.library().random(n).unwrap()
    }

    /// The two songs as a list, nothing after them.
    fn plays(&self, songs: [&Song; 2]) {
        let songs = songs.into_iter().cloned().collect();
        self.player
            .play_list(songs, 0, Box::new(Silence), Start::Cut, Pause::Keep);
    }

    /// Puts a file that will not play where the song's download would be, as if the cache
    /// had been cut short or trimmed under it.
    fn spoil(&self, song: &Song) {
        let audio = self.dir.path().join("audio");
        std::fs::create_dir_all(&audio).unwrap();
        std::fs::write(
            audio.join(format!("{}.{}", song.id, song.suffix)),
            b"not audio",
        )
        .unwrap();
    }

    /// Waits until `heard` holds for the status, collecting events; false after `PATIENCE`.
    fn until(&mut self, heard: impl Fn(&Status) -> bool) -> bool {
        let end = Instant::now() + PATIENCE;
        while Instant::now() < end {
            // The status first: what was told before it was published is collected then.
            let done = heard(&self.player.status());
            self.events.extend(self.player.events().try_iter());
            if done {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    /// Waits for `event`, which may come after the status that goes with it; false after
    /// `PATIENCE`.
    fn told(&mut self, event: &Event) -> bool {
        let end = Instant::now() + PATIENCE;
        while !self.events.contains(event) {
            let left = end.saturating_duration_since(Instant::now());
            let Ok(next) = self.player.events().recv_timeout(left) else {
                return false;
            };
            self.events.push(next);
        }
        true
    }

    /// Lets the scene run for `seconds`, collecting events.
    fn hold(&mut self, seconds: f64) {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < end {
            self.events.extend(self.player.events().try_iter());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn failed(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Failed { song, .. } => Some(song.title.as_str()),
                _ => None,
            })
            .collect()
    }
}

fn playing(id: &str) -> impl Fn(&Status) -> bool + '_ {
    move |status| status.song.as_ref().is_some_and(|song| song.id == id)
}

fn sings(id: &str) -> impl Fn(&Status) -> bool + '_ {
    move |status| {
        status
            .voices
            .iter()
            .any(|(voice, level, _)| voice == id && *level > HEARD)
    }
}

fn voice(song: &Song) -> Part {
    Part {
        song: song.clone(),
        gain: 1.0,
        start_s: 0.0,
        ending: Ending::Loop,
        place: Place::Flat,
        strip: Strip::default(),
    }
}

/// Fenster or Wetter, then a mode that queues a list: the list's song takes over, and when
/// its file has to be fetched again the old choir must not come back.
#[test]
fn a_stale_choir_does_not_return_after_a_list_takes_over() {
    let mut stage = Stage::new();
    let songs = stage.songs(3);
    let (a, b, c) = (&songs[0], &songs[1], &songs[2]);

    stage.player.scene(vec![voice(a), voice(b)], 0.2);
    assert!(stage.until(sings(&a.id)), "the choir never sang");

    stage.spoil(c);
    stage.player.follow(vec![c.clone()], Box::new(Silence));
    // Its position moves: the spoiled file is announced for a moment before it fails.
    let c_alone = |status: &Status| {
        playing(&c.id)(status)
            && status.position_s > MOVED_S
            && !sings(&a.id)(status)
            && !sings(&b.id)(status)
    };
    assert!(stage.until(c_alone), "the list's song did not take over");
    stage.hold(3.0);
    let status = stage.player.status();
    assert!(c_alone(&status), "the old choir came back: {status:?}");
    assert!(stage.failed().is_empty(), "reported: {:?}", stage.failed());
}

/// Seconds left of a song when the scene jumps near its end.
const NEAR_END_S: f64 = 2.0;

/// A list that ends with itself (Fahrzeit): its last song plays to its own end, nothing
/// follows, and the player idles.
#[test]
fn a_list_without_a_follow_up_ends_in_silence() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    let (first, last) = (&songs[0], &songs[1]);

    stage.plays([first, last]);
    stage.player.skip();
    let known = |status: &Status| playing(&last.id)(status) && status.length_s.is_some();
    assert!(stage.until(known), "the list never reached its last song");

    let length = stage.player.status().length_s.unwrap();
    stage.player.seek(length - NEAR_END_S);
    let idle = |status: &Status| status.song.is_none();
    assert!(stage.until(idle), "the player did not end with the list");
    assert!(stage.told(&Event::Idle), "no idle event");

    let strangers = stage
        .events
        .iter()
        .filter(|event| matches!(event, Event::Playing(s) if s.id != first.id && s.id != last.id))
        .count();
    assert_eq!(strangers, 0, "a song of its own followed the list");
}

/// The queue by hand: a jump out of a pause plays its song, back returns, and a song
/// added next is the one that follows.
#[test]
fn the_queue_is_played_by_hand() {
    let mut stage = Stage::new();
    let songs = stage.songs(4);
    let (a, b, c, x) = (&songs[0], &songs[1], &songs[2], &songs[3]);
    stage.player.play_list(
        vec![a.clone(), b.clone(), c.clone()],
        0,
        Box::new(Silence),
        Start::Cut,
        Pause::Keep,
    );
    assert!(stage.until(playing(&a.id)), "the list never began");

    stage.player.pause();
    assert!(stage.until(|status| status.paused), "no pause");
    let key = stage.player.status().queue.entries()[2].key;
    stage.player.jump(key);
    let heard = |id: &str, status: &Status| {
        playing(id)(status) && !status.paused && status.position_s > 0.0
    };
    assert!(stage.until(|status| heard(&c.id, status)), "still paused");

    stage.player.back();
    assert!(stage.until(|status| heard(&b.id, status)), "no way back");

    stage.player.edit(Edit::Add {
        songs: vec![x.clone()],
        spot: Spot::Next,
    });
    let follows = |status: &Status| {
        let next = status.next.as_ref();
        next.is_some_and(|(song, _)| song.id == x.id)
    };
    assert!(stage.until(follows), "the added song does not follow");
    assert!(stage.failed().is_empty(), "reported: {:?}", stage.failed());
}

/// Puls tapping between two tempos: X, Y, X while X is still on its way. X plays.
#[test]
fn a_song_asked_for_again_while_on_its_way_plays() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    let (x, y) = (&songs[0], &songs[1]);

    stage.player.start(x.clone(), None, Start::Cut);
    stage.player.start(y.clone(), None, Start::Cut);
    stage.player.start(x.clone(), None, Start::Cut);
    assert!(stage.until(playing(&x.id)), "silence after X, Y, X");
}

/// A song whose cached file will not play (trimmed, cut short) is fetched again and
/// plays, quietly, even though the chooser has another song ready to follow; that one
/// waits instead of filling the gap.
#[test]
fn a_started_song_with_a_spoiled_file_plays() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    let (song, after) = (&songs[0], &songs[1]);

    stage.spoil(song);
    stage.plays([song, after]);
    // Heard for a second: the fresh file plays (the spoiled one fails at once).
    let heard = |status: &Status| playing(&song.id)(status) && status.position_s > 1.0;
    assert!(stage.until(heard), "the song was skipped");
    let jumped = stage
        .events
        .iter()
        .any(|event| matches!(event, Event::Playing(s) if s.id == after.id));
    assert!(
        !jumped,
        "the follow-up played while the song was fetched again"
    );
    assert!(stage.failed().is_empty(), "reported: {:?}", stage.failed());
}

/// A song whose file will not play and cannot be fetched again (gone from the library)
/// is reported once, and the chooser's next song follows: the music goes on.
#[test]
fn a_lost_song_is_reported_and_the_next_one_follows() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    let after = &songs[1];
    let lost = Song {
        id: "gone-from-the-library".to_string(),
        ..songs[0].clone()
    };

    stage.spoil(&lost);
    stage.plays([&lost, after]);
    assert!(stage.until(playing(&after.id)), "silence after a lost song");
    assert_eq!(stage.failed(), vec![lost.title.as_str()]);
}

/// A voice whose cached file will not play comes back, quietly, and the others keep
/// singing.
#[test]
fn a_voice_with_a_spoiled_file_comes_back() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    let (a, b) = (&songs[0], &songs[1]);

    stage.spoil(a);
    stage.player.scene(vec![voice(a), voice(b)], 0.2);
    let both = |status: &Status| sings(&a.id)(status) && sings(&b.id)(status);
    assert!(stage.until(both), "the spoiled voice never came back");
    assert!(stage.failed().is_empty(), "reported: {:?}", stage.failed());
}

/// Wetter asks for its voices four times a second; the same voices keep singing without
/// a break or a second download.
#[test]
fn voices_asked_for_again_and_again_keep_singing() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    let (a, b) = (&songs[0], &songs[1]);

    let both = |status: &Status| sings(&a.id)(status) && sings(&b.id)(status);
    let ask = |stage: &mut Stage| {
        stage.player.scene(vec![voice(a), voice(b)], 0.5);
        stage.hold(0.25);
    };

    // Until both sing (renders of other scenes may slow the first downloads).
    let end = Instant::now() + PATIENCE;
    while !both(&stage.player.status()) {
        assert!(Instant::now() < end, "the voices never sang together");
        ask(&mut stage);
    }
    // Then asked for again and again, they keep singing.
    for _ in 0..12 {
        ask(&mut stage);
        assert!(both(&stage.player.status()), "a voice dropped out");
    }
    assert!(stage.failed().is_empty(), "reported: {:?}", stage.failed());
}

#[test]
fn whether_points_are_heard_binaurally_is_known_from_the_start() {
    let mut stage = Stage::new();
    let first = stage.player.status().binaural;

    // A few ticks later the runner has read the engine's status for sure.
    let start = Instant::now();
    assert!(stage.until(|_| start.elapsed() > Duration::from_millis(500)));
    assert_eq!(first, stage.player.status().binaural);
}

#[test]
fn sounds_come_back_for_exactly_the_songs_named() {
    let stage = Stage::new();
    let songs = stage.songs(5);
    let named: Vec<Song> = songs.iter().take(3).cloned().collect();

    let sounds = stage.player.library().sounds(named.clone()).unwrap();

    let mut got: Vec<&str> = sounds.iter().map(|s| s.song.id.as_str()).collect();
    let mut want: Vec<&str> = named.iter().map(|s| s.id.as_str()).collect();
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

/// Whether the status' sound path is of `origin` and names `change`.
fn way(origin: Origin, change: Change) -> impl Fn(&Status) -> bool {
    move |status| {
        status
            .path
            .as_ref()
            .is_some_and(|path| path.origin == origin && path.changes.contains(&change))
    }
}

/// The status puts the sound path together from the core, the library and the timer. The
/// demo lists its songs finer than it renders them, so `Transcoded` says nothing here: the
/// transfer does.
#[test]
fn the_sound_path_knows_song_mode_and_sleep_timer() {
    let mut stage = Stage::new();
    let songs = stage.songs(3);
    let (a, b) = (&songs[0], &songs[1]);

    stage.plays([a, b]);
    let as_stored = |status: &Status| {
        status.path.as_ref().is_some_and(|path| {
            path.origin == Origin::Song
                && path.transfer.format == TransferFormat::Original
                && !path.changes.contains(&Change::SleepTimer)
        })
    };
    assert!(stage.until(as_stored), "{:?}", stage.player.status().path);

    stage.player.sleep(Sleep::After(Duration::from_secs(1)));
    assert!(
        stage.until(way(Origin::Song, Change::SleepTimer)),
        "the fade is not named"
    );

    stage.player.sleep(Sleep::Off);
    stage.player.scene(vec![voice(&songs[2])], 0.2);
    assert!(stage.until(way(Origin::Mode, Change::Mode)), "no mode");
}

#[test]
fn the_sound_path_names_a_transfer_asked_converted() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    // Set while it runs, as the settings page does.
    let mut settings = stage.player.settings();
    settings.transcode.format = TransferFormat::Opus;
    stage.player.set(settings);

    stage.plays([&songs[0], &songs[1]]);

    let converted = |status: &Status| {
        way(Origin::Song, Change::Transcoded)(status)
            && status.path.as_ref().is_some_and(|path| {
                path.transfer.format == TransferFormat::Opus && path.transfer.kbps > 0
            })
    };
    assert!(stage.until(converted), "{:?}", stage.player.status().path);
}

/// A player over servers that cannot answer: its own cache, the silent device.
fn offline_player(url: &str) -> (tempfile::TempDir, Player, SettingsCell) {
    let dir = tempfile::tempdir().unwrap();

    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    settings.navidrome.url = url.to_string();
    let cell = SettingsCell::new(settings.clone());
    let library = Library::open(&settings, dir.path(), dir.path().join("history.yaml")).unwrap();
    let player = Player::with_library(cell.clone(), library, dir.path().to_path_buf()).unwrap();
    (dir, player, cell)
}

/// No server set up: the player opens, every load says why it fails.
#[test]
fn a_player_opens_without_servers_and_loads_fail() {
    let (_dir, player, _) = offline_player("");
    let failed = player.library().random(1);

    assert!(failed.is_err(), "a library without servers gave songs");
    assert!(!player.library().has_audiomuse());
}

/// Servers that nothing listens on: the player opens, loads fail with the server's name.
#[test]
fn a_player_opens_with_unreachable_servers() {
    let (_dir, player, _) = offline_player("http://127.0.0.1:9");
    let failed = player.library().random(1);

    let Err(why) = failed else {
        panic!("an unreachable server gave songs");
    };
    assert!(why.to_string().starts_with("Navidrome"), "{why}");
}

/// The player and its owner hold one settings value: a set through the player shows in
/// the owner's cell at once.
#[test]
fn the_player_shares_its_settings_cell() {
    const VOLUME: f32 = 0.25;
    let (_dir, player, cell) = offline_player("");
    let mut settings = cell.get();
    settings.output.volume = VOLUME;
    player.set(settings);
    let seen = cell.get().output.volume;

    assert_eq!(seen, VOLUME);
}

/// An album is one piece: its songs join without a fade whatever the mix settings say
/// (the default is a smart mix). Out of order its songs mix as ever.
#[test]
fn an_album_played_in_order_is_never_faded() {
    let mut stage = Stage::new();
    let album = stage.songs(1)[0].album_id.clone();
    let (_, songs) = stage.player.library().album(&album).unwrap();
    let joined = |id: &str, status: &Status| {
        let next = status.next.as_ref();
        next.is_some_and(|(song, made)| song.id == id && *made == Made::Gapless)
    };

    stage.plays([&songs[0], &songs[1]]);
    let second = songs[1].id.clone();
    assert!(stage.until(|status| joined(&second, status)), "a fade");
    // The plan that used to replace the first answer does not come either.
    stage.hold(3.0);
    assert!(joined(&second, &stage.player.status()), "faded later");

    stage.plays([&songs[0], &songs[2]]);
    let third = songs[2].id.clone();
    let known = |status: &Status| {
        let next = status.next.as_ref();
        next.is_some_and(|(song, _)| song.id == third)
    };
    assert!(stage.until(known), "nothing follows");
    assert!(
        !joined(&third, &stage.player.status()),
        "gapless over a gap"
    );
}

/// A mode's ambience is heard as no song while the queue waits, and leaving brings the song
/// back where it was.
#[test]
fn an_ambience_gives_the_queue_back() {
    const SOMEWHERE_S: f64 = 30.0;
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    stage.plays([&songs[0], &songs[1]]);
    assert!(stage.until(playing(&songs[0].id)), "it never began");
    stage.player.seek(SOMEWHERE_S);
    let there = |status: &Status| status.position_s > SOMEWHERE_S;
    assert!(stage.until(there), "the seek went nowhere");

    stage.player.ambience("feuer", 0.2);
    let burns = |status: &Status| {
        status.queue.waits().is_some()
            && status.position_s > 0.0
            && status.position_s < MOVED_S * 4.0
    };
    assert!(stage.until(burns), "no ambience");
    let status = stage.player.status();
    assert_eq!(status.ambience.as_deref(), Some("feuer"));
    assert_eq!(status.song, None);
    assert!(stage.dir.path().join("ambience-1/feuer.wav").is_file());

    stage.player.to_queue(0.2);
    let back = |status: &Status| playing(&songs[0].id)(status) && status.position_s > SOMEWHERE_S;
    assert!(stage.until(back), "the song is not back");
    assert_eq!(stage.player.status().ambience, None);
    assert!(stage.failed().is_empty(), "{:?}", stage.failed());
}

/// Closed in the middle of a song and opened again: the queue is there, silent, and goes
/// on where it was.
#[test]
fn the_queue_survives_a_restart() {
    const SOMEWHERE_S: f64 = 30.0;
    let mut stage = Stage::new();
    let songs = stage.songs(3);
    stage.player.keep_queue(stage.dir.path().join("queue.yaml"));
    stage
        .player
        .play_list(songs.clone(), 1, Box::new(Silence), Start::Cut, Pause::Keep);
    assert!(stage.until(playing(&songs[1].id)), "the list never began");
    stage.player.seek(SOMEWHERE_S);
    let there = |status: &Status| status.position_s > SOMEWHERE_S;
    assert!(stage.until(there), "the seek went nowhere");

    stage.reopen();
    stage.player.keep_queue(stage.dir.path().join("queue.yaml"));
    let back = |status: &Status| status.queue.entries().len() == songs.len();
    assert!(stage.until(back), "the queue is gone");
    let status = stage.player.status();
    let waits = status.queue.waits().expect("it does not wait");
    assert!(waits > SOMEWHERE_S, "it waits at {waits}");
    assert_eq!(status.song, None, "it plays by itself");

    stage.player.resume();
    let goes_on = |status: &Status| playing(&songs[1].id)(status) && status.position_s > waits;
    assert!(stage.until(goes_on), "it does not go on");
}

/// Closed right after another album was put on: the song cut off was not told to the server,
/// so the queue laid aside must not say it was, or no run ever tells it.
#[test]
fn a_song_cut_off_by_closing_is_still_to_be_counted() {
    const MOST: f64 = 0.8;
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    stage.player.keep_queue(stage.dir.path().join("queue.yaml"));
    stage
        .player
        .put_on(songs[..1].to_vec(), 0, Box::new(Silence), Guests::Never);
    assert!(stage.until(playing(&songs[0].id)), "it never began");
    let most = f64::from(songs[0].duration_s) * MOST;
    stage.player.seek(most);
    let there = |status: &Status| status.position_s > most;
    assert!(stage.until(there), "the seek went nowhere");

    stage
        .player
        .put_on(songs[1..].to_vec(), 0, Box::new(Silence), Guests::Never);
    stage.reopen();
    let kept = std::fs::read_to_string(stage.dir.path().join("begun.yaml")).unwrap();
    assert!(kept.contains("counted: false"), "{kept}");
}

/// A station is named while it plays; a mode's scene hides it until the queue is back, any
/// other choice of music ends it.
#[test]
fn a_station_plays_until_other_music_is_chosen() {
    let stage = &mut Stage::new();
    let pool = stage.songs(40);
    let other = pool[0].clone();
    stage.player.tune(Station::Mixed, pool);
    assert!(
        stage.until(|status| { status.station == Some(Station::Mixed) && status.song.is_some() })
    );

    stage.player.scene(vec![voice(&other)], 0.1);
    assert!(stage.until(|status| { status.scene && status.station.is_none() }));
    stage.player.to_queue(0.1);
    assert!(stage.until(|status| { status.station == Some(Station::Mixed) }));

    stage.player.follow(Vec::new(), Box::new(Silence));
    assert!(stage.until(|status| status.station.is_none()));
}

/// "Repeat all", kept from before, must not hold a station on its first song.
#[test]
fn a_station_goes_on_despite_repeat() {
    let stage = &mut Stage::new();
    let pool = stage.songs(40);
    stage.player.edit(Edit::Repeat(Repeat::All));
    stage.player.tune(Station::Mixed, pool);
    assert!(stage.until(|status| status.station.is_some() && status.song.is_some()));

    let first = stage.player.status().song.expect("a song").id;
    stage.player.skip();
    let other = |status: &Status| status.song.as_ref().is_some_and(|song| song.id != first);
    assert!(stage.until(other), "the first song again");
}

/// The status names the output open; the one of the settings is the asked one.
#[test]
fn the_status_names_the_open_output() {
    let mut stage = Stage::new();
    let asked = Opened {
        id: SILENT.to_string(),
        held: Held::Asked,
        sharing: Sharing::Shared,
        // What cpal picks on `alsa:null`.
        rate: 48_000,
        format: Format::F32,
    };
    let told = |status: &Status| status.output.as_ref() == Some(&asked);
    assert!(stage.until(told), "{:?}", stage.player.status().output);
}

/// Another output is taken at once, in the middle of a song.
#[test]
fn a_new_output_plays_the_song_on() {
    let mut stage = Stage::new();
    let songs = stage.songs(2);
    stage.plays([&songs[0], &songs[1]]);
    let moved = |status: &Status| playing(&songs[0].id)(status) && status.position_s > MOVED_S;
    assert!(stage.until(moved), "it never began");
    let before = stage.player.status().position_s;

    let mut settings = stage.player.settings();
    settings.output.layout = Layout::Quad;
    stage.player.set(settings);
    let end = Instant::now() + Duration::from_secs(10);
    while stage.player.status().layout != Layout::Quad {
        assert!(Instant::now() < end, "the layout stayed");
        std::thread::sleep(Duration::from_millis(20));
    }

    let on =
        |status: &Status| playing(&songs[0].id)(status) && status.position_s > before + MOVED_S;
    assert!(stage.until(on), "the song stopped");
    let at = stage.player.status().position_s;
    assert!(at < before + 10.0, "it jumped from {before} to {at}");
}

/// Seconds of a song heard before "next", so the bars asked for as it began are there.
const BEFORE_SKIP_S: f64 = 2.0;

/// Smart mix on, as by default: "next" waits for the bar line and mixes into the next song.
#[test]
fn next_waits_for_the_bar_and_mixes_over() {
    let mut stage = Stage::new();
    let library = stage.player.library().clone();
    let found = library.search("Kran 14", 1).unwrap();
    let (_, songs) = library.album(&found.songs[0].album_id).unwrap();
    // Not two neighbours of the album: those would join without a fade anyway.
    let (a, b) = (songs[0].clone(), songs[2].clone());
    // Kept on disk, so the player's own job has it at once.
    library.grid(&a).unwrap().expect("bars of the first song");

    stage.plays([&a, &b]);
    // Planned: the start of the next song is analysed and kept. That takes long on a busy
    // machine; the skip's own job then only reads it, within the hold.
    let planned = |status: &Status| {
        let next = status.next.as_ref();
        next.is_some_and(|(_, made)| !matches!(made, Made::Crossfade { why } if why == "planning"))
    };
    let ready = |status: &Status| {
        playing(&a.id)(status) && planned(status) && status.position_s > BEFORE_SKIP_S
    };
    assert!(stage.until(ready), "the next song was not planned");
    stage.hold(BEFORE_SKIP_S);
    stage.player.skip();

    assert!(stage.until(|status| status.skip_waits), "it did not wait");
    assert!(playing(&a.id)(&stage.player.status()));
    assert!(stage.until(playing(&b.id)), "the next song never came");
    let status = stage.player.status();
    assert!(!status.skip_waits && status.mixed.is_some(), "{status:?}");
    let mixing = Event::Mixing {
        from: a.clone(),
        to: b.clone(),
    };
    assert!(stage.told(&mixing), "cut instead of mixed");
}

/// The log says which songs a station chose: also the one cut off by other music, though the
/// chooser is another by then.
#[test]
fn the_log_tells_a_stations_songs_apart() {
    let mut stage = Stage::new();
    let mut pool = stage.songs(41);
    let own = pool.pop().unwrap();
    pool.retain(|song| song.id != own.id);
    let id = own.id.clone();
    stage.player.tune(Station::Mixed, pool);
    let moved = |status: &Status| status.song.is_some() && status.position_s > MOVED_S;
    assert!(stage.until(moved), "the station never began");

    stage
        .player
        .put_on(vec![own], 0, Box::new(Silence), Guests::Never);
    let chosen = |status: &Status| {
        status.song.as_ref().is_some_and(|song| song.id == id) && status.position_s > MOVED_S
    };
    assert!(stage.until(chosen), "the chosen song never began");
    stage.reopen();

    let log = std::fs::read_to_string(stage.dir.path().join("history.yaml")).unwrap();
    assert_eq!(log.matches("- year:").count(), 2, "{log}");
    assert_eq!(log.matches("radio: true").count(), 1, "{log}");
    assert!(log.find("radio: true") < log.rfind("- year:"), "{log}");
}

/// A song the person lined up while a station plays is not the station's.
#[test]
fn a_song_added_by_hand_is_not_the_stations() {
    let mut stage = Stage::new();
    let mut pool = stage.songs(41);
    let own = pool.pop().unwrap();
    pool.retain(|song| song.id != own.id);
    let id = own.id.clone();
    stage.player.tune(Station::Mixed, pool);
    let moved = |status: &Status| status.song.is_some() && status.position_s > MOVED_S;
    assert!(stage.until(moved), "the station never began");

    stage.player.edit(Edit::Add {
        songs: vec![own],
        spot: Spot::Next,
    });
    stage.player.skip();
    let added = |status: &Status| {
        status.song.as_ref().is_some_and(|song| song.id == id) && status.position_s > MOVED_S
    };
    assert!(stage.until(added), "the added song never began");
    stage.reopen();

    let log = std::fs::read_to_string(stage.dir.path().join("history.yaml")).unwrap();
    assert_eq!(log.matches("- year:").count(), 2, "{log}");
    assert_eq!(log.matches("radio: true").count(), 1, "{log}");
    assert!(log.find("radio: true") < log.rfind("- year:"), "{log}");
}
