//! The queue carried from one device to another over a real Navidrome: that of
//! `tools/navidrome.sh`, which runs the parts one after the other, each under its own
//! machine name (`tools/navidrome.sh devices`).
//!
//! ```text
//!   part "a": plays, pauses ──▶ server ──▶ part "b": lists it, takes it up, skips, quits
//!                                  └────▶ part "back" (device a): lists that of b
//! ```

use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_navidrome::{Client, Config};
use klang_player::{Guests, Muse, Player, Settings, SettingsCell, Silence, Song, Status};

const PART_VAR: &str = "KLANG_TEST_PART";
const DIR_VAR: &str = "KLANG_TEST_DIR";
const URL_VAR: &str = "KLANG_TEST_NAVIDROME_URL";
const USER_VAR: &str = "KLANG_TEST_NAVIDROME_USER";
const PASSWORD_VAR: &str = "KLANG_TEST_NAVIDROME_PASSWORD";

/// The machine names the script gives the two devices.
const DEVICE_A: &str = "geralt-a";
const DEVICE_B: &str = "geralt-b";

const ALBUM: &str = "Slow Orchard";
/// Which song of it device a plays, and from which second on it pauses.
const SONG: usize = 1;
const PLACE_S: f64 = 8.0;
const NEAR_S: f64 = 3.0;
/// The player saves at most every 10 s.
const PATIENCE: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(100);

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: tools/navidrome.sh devices"))
}

fn client() -> Client {
    let config = Config {
        url: var(URL_VAR),
        user: var(USER_VAR),
        password: var(PASSWORD_VAR),
    };
    Client::new(&config).unwrap()
}

/// The player of device `name`, its queue kept in its own folder. The password stays in
/// memory: no key store.
fn open(name: &str) -> Player {
    let dir = PathBuf::from(var(DIR_VAR)).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let mut settings = Settings::default();
    settings.navidrome.url = var(URL_VAR);
    settings.navidrome.user = var(USER_VAR);
    settings.navidrome.password = var(PASSWORD_VAR);
    settings.output.device = Some("alsa:null".to_string());
    let settings = SettingsCell::new(settings);
    let history = dir.join("history.yaml");
    let player = Player::open_in(settings, Muse::Skip, dir.join("cache"), history).unwrap();
    player.keep_queue(dir.join("queue.yaml"));
    player
}

fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + PATIENCE;
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(STEP);
    }
}

fn status_where(player: &Player, what: &str, is: impl Fn(&Status) -> bool) -> Status {
    until(what, || Some(player.status()).filter(|status| is(status)))
}

fn songs(client: &Client) -> Vec<Song> {
    let found = client.search(ALBUM, 10).unwrap();
    let album = found.albums.iter().find(|album| album.name == ALBUM);
    client.album(&album.expect("the album").id).unwrap().1
}

/// The entry from another device as `player` lists it: (device, song id, second, id).
fn listed(player: &Player, device: &str) -> (String, f64, u32) {
    let status = status_where(player, "the other device's queue is listed", |status| {
        status.begun.iter().any(|one| one.device() == Some(device))
    });
    let one = status.begun.iter().find(|one| one.device() == Some(device));
    let one = one.expect("listed");
    let song = one.song().expect("a song").id.clone();
    (song, one.position_s(), one.id)
}

fn plays_and_pauses() {
    let client = client();
    let songs = songs(&client);
    let player = open(DEVICE_A);
    player.put_on(songs.clone(), SONG, Box::new(Silence), Guests::Never);
    status_where(&player, "the song plays", |status| status.position_s > 0.5);
    player.seek(PLACE_S);
    status_where(&player, "the jump", |status| status.position_s >= PLACE_S);
    player.pause();

    let saved = until("the pause is saved, the player still open", || {
        let queue = client.play_queue().unwrap()?;
        (queue.position_s >= PLACE_S).then_some(queue)
    });
    assert_eq!(saved.changed_by, format!("klang ({DEVICE_A})"));
    assert_eq!(saved.current.as_deref(), Some(songs[SONG].id.as_str()));
    assert_eq!(saved.songs.len(), songs.len());
}

fn takes_it_up() {
    let songs = songs(&client());
    let player = open(DEVICE_B);
    let (song, position_s, id) = listed(&player, DEVICE_A);
    assert_eq!(song, songs[SONG].id);
    assert!((position_s - PLACE_S).abs() < NEAR_S, "{position_s}");
    assert!(player.status().song.is_none(), "nothing replaced unasked");

    player.take_up(id, Box::new(Silence));
    let status = status_where(&player, "it plays on", |status| {
        status.song.is_some() && status.position_s >= PLACE_S
    });
    assert_eq!(
        status.song.map(|song| song.id),
        Some(songs[SONG].id.clone())
    );
    assert!(status.begun.iter().all(|one| one.device().is_none()));

    // On to the next song and quit at once: saved as the player closes.
    player.skip();
    status_where(&player, "the next song", |status| {
        let id = status.song.as_ref().map(|song| &song.id);
        id == Some(&songs[SONG + 1].id)
    });
}

/// Device a again: its own queue is still there, that of b beside it.
fn comes_back() {
    let songs = songs(&client());
    let player = open(DEVICE_A);
    let (song, _, _) = listed(&player, DEVICE_B);
    assert_eq!(song, songs[SONG + 1].id);
    let status = player.status();
    let queue = status.queue.entries();
    assert_eq!(queue.len(), songs.len(), "the queue here stays");
    assert!(status.queue.waits().is_some());
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh devices"]
fn a_queue_goes_from_one_device_to_the_other() {
    match var(PART_VAR).as_str() {
        "a" => plays_and_pauses(),
        "b" => takes_it_up(),
        "back" => comes_back(),
        other => panic!("no part {other}"),
    }
}
