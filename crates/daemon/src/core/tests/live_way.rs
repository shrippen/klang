//! The way of Navidrome's plugin, from end to end: a real server and a real Musicgraph
//! over a made-up graph (`tools/navidrome-graph.py`), started and run by
//! `tools/navidrome.sh way`.
//!
//! ```text
//!  Step 01 ──▶ Step 02 ──▶ … ──▶ Step 44        Alone (linked to nothing)
//!  Step 01 Again ──▶ Step 02
//! ```

use std::fs;
use std::process::Command;

use super::*;
use klang_player::{Library, Song};
use klang_wire::{After, Found, Guests, Live, Property, WayBy, WayEnd, What};

const URL_VAR: &str = "KLANG_TEST_NAVIDROME_URL";
const USER_VAR: &str = "KLANG_TEST_NAVIDROME_USER";
const PASSWORD_VAR: &str = "KLANG_TEST_NAVIDROME_PASSWORD";
/// The graph file the plugin reads, as this machine sees it.
const GRAPH_VAR: &str = "KLANG_TEST_WAY_GRAPH";
/// What the window gets; `troubles.js` words them.
const NO_SERVER_WAYS: &str = "Navidrome finds no ways any more: is its plugin still on?";
const PLUGIN_FAILED: &str = "Navidrome's plugin failed to find a way; the server's log says why";
const TOO_SLOW: &str = "Navidrome: Navidrome took too long to answer";
/// A way may take 25 s, and connecting asks both servers.
const PATIENCE: Duration = Duration::from_secs(60);

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: tools/navidrome.sh way"))
}

/// A core that plays on a null device, its settings and secrets in a folder of its own.
fn core_for(url: &str) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let mut settings = Settings::default();
    settings.navidrome.url = url.to_string();
    settings.navidrome.user = var(USER_VAR);
    settings.navidrome.password = var(PASSWORD_VAR);
    settings.navidrome.plain_login_plays = url.to_string();
    settings.output.device = Some("alsa:null".to_string());

    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    core.settings = SettingsCell::new(settings);
    core.connect();

    (dir, core)
}

/// Polls until an update is `wanted`; everything that came.
fn poll_until(core: &mut Core, what: &str, wanted: impl Fn(&Update) -> bool) -> Vec<Update> {
    let start = Instant::now();
    let mut updates = Vec::new();
    while start.elapsed() < PATIENCE {
        let came = core.poll();
        let done = came.iter().any(&wanted);
        updates.extend(came);
        if done {
            return updates;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{what} never came: {updates:?}");
}

/// Connected; whether the server was told to find ways itself.
fn connected(core: &mut Core, ways: bool) -> bool {
    let ready = |update: &Update| matches!(update, Update::Ready { ready: true, .. });
    let told = |update: &Update| {
        let json = value_of(update, Property::Player(Live::Connection));
        json.is_some_and(|json| json.contains(r#""serverWays":true"#))
    };
    let mut updates = poll_until(core, "the player", ready);
    if ways && !updates.iter().any(told) {
        updates = poll_until(core, "the server's ways", told);
    }
    // Told after the checks: a server without them gets the time to claim them.
    let until = Instant::now() + Duration::from_secs(2);
    while !ways && Instant::now() < until {
        updates.extend(core.poll());
        std::thread::sleep(Duration::from_millis(50));
    }

    updates.iter().any(told)
}

fn songs(library: &Library) -> HashMap<String, Song> {
    let found = library.search("Step", 100).unwrap().songs;
    let alone = library.search("Alone", 5).unwrap().songs;
    found
        .into_iter()
        .chain(alone)
        .map(|song| (song.title.clone(), song))
        .collect()
}

fn end(what: What, id: &str) -> WayEnd {
    WayEnd {
        what,
        id: id.to_string(),
    }
}

fn song_end(songs: &HashMap<String, Song>, title: &str) -> WayEnd {
    end(What::Song, &songs[title].id)
}

/// What the way of Navidrome came to: the titles, whether both ends are one, the outcome.
struct Came {
    titles: Vec<String>,
    ids: Vec<String>,
    same: bool,
    outcome: Outcome,
}

fn way(core: &mut Core, from: WayEnd, to: WayEnd, count: usize) -> Came {
    let id = core.load_way(from, to, count, WayBy::Navidrome);
    let mine = |update: &Update| matches!(update, Update::Loaded { id: of, .. } if *of == id);
    let updates = poll_until(core, "the way", mine);
    let outcome = reports(&updates).pop().unwrap().outcome;
    let text = updates
        .iter()
        .find_map(|update| value_of(update, Property::Library(Found::Way)));
    let told: Value = serde_json::from_str(text.unwrap_or(r#"{"songs":[]}"#)).unwrap();
    let all = told["songs"].as_array().unwrap();
    let of = |key: &str| {
        all.iter()
            .map(|song| song[key].as_str().unwrap().to_string())
            .collect()
    };

    Came {
        titles: of("title"),
        ids: of("id"),
        same: told["same"] == true,
        outcome,
    }
}

/// "Step 07" is step 7; "Step 01 Again" is step 1.
fn step(title: &str) -> usize {
    title[5..7].parse().unwrap()
}

/// The way runs down the chain: every song after the one before it.
fn assert_downhill(titles: &[String], count: usize) {
    assert_eq!(titles.len(), count, "{titles:?}");
    let down = titles
        .windows(2)
        .all(|pair| step(&pair[0]) < step(&pair[1]));
    assert!(down, "{titles:?}");
}

#[test]
#[ignore = "needs a Navidrome without the plugin: tools/navidrome.sh way"]
fn a_server_without_the_plugin_is_not_offered() {
    let (_dir, mut core) = core_for(&var(URL_VAR));

    assert!(!connected(&mut core, false));
    // As after a plugin turned off since the connect.
    let songs = songs(&core.library().unwrap());
    let (from, to) = (song_end(&songs, "Step 01"), song_end(&songs, "Step 44"));
    let outcome = way(&mut core, from, to, 10).outcome;
    assert_eq!(outcome, Outcome::Failed(NO_SERVER_WAYS.into()));
}

#[test]
#[ignore = "needs a Navidrome with Musicgraph: tools/navidrome.sh way"]
fn a_way_of_the_plugin_goes_from_end_to_end() {
    let (_dir, mut core) = core_for(&var(URL_VAR));
    assert!(connected(&mut core, true));
    let library = core.library().unwrap();
    let songs = songs(&library);
    let first_and_last = || (song_end(&songs, "Step 01"), song_end(&songs, "Step 44"));

    for count in [10, 20, 40] {
        let (from, to) = first_and_last();
        let came = way(&mut core, from, to, count);
        assert_eq!(came.outcome, Outcome::Ok);
        assert_downhill(&came.titles, count);
        assert_eq!(came.titles[0], "Step 01");
        assert_eq!(came.titles[count - 1], "Step 44");
    }

    // An album stands with its most played song (the demo's tests count plays), here none
    // is played: the first of the two.
    let again = &songs["Step 01 Again"];
    let last = library.song(&songs["Step 44"].id).unwrap();
    let artist = end(What::Artist, &last.album_artists[0].id);
    let came = way(&mut core, end(What::Album, &again.album_id), artist, 10);
    assert_downhill(&came.titles, 10);
    assert!(came.titles[0].starts_with("Step 01"), "{:?}", came.titles);
    assert_eq!(came.titles[9], "Step 44");

    let came = way(
        &mut core,
        song_end(&songs, "Step 01"),
        song_end(&songs, "Alone"),
        10,
    );
    assert_eq!((came.outcome, came.same), (Outcome::Empty, false));
    assert!(came.titles.is_empty());

    let came = way(
        &mut core,
        song_end(&songs, "Step 01"),
        song_end(&songs, "Step 01"),
        10,
    );
    assert_eq!((came.outcome, came.same), (Outcome::Empty, true));

    // The way is played and kept as the window does it.
    let (from, to) = first_and_last();
    let came = way(&mut core, from, to, 10);
    core.play_from(&came.ids, 0, After::Next, Guests::Never);
    let start = Instant::now();
    let playing = |core: &Core| {
        let status = core.player.as_ref().unwrap().status();
        status.song.map(|song| song.id) == Some(came.ids[0].clone()) && status.position_s > 0.0
    };
    while !playing(&core) {
        assert!(start.elapsed() < PATIENCE, "the way does not play");
        core.poll();
        std::thread::sleep(Duration::from_millis(50));
    }

    let id = core.new_playlist("A way", came.ids.clone());
    let mine = |update: &Update| matches!(update, Update::Loaded { id: of, .. } if *of == id);
    let updates = poll_until(&mut core, "the playlist", mine);
    assert_eq!(reports(&updates).pop().unwrap().outcome, Outcome::Ok);
    let lists = library.playlists().unwrap();
    let made = lists.iter().find(|list| list.name == "A way").unwrap();
    let (_, kept) = library.playlist(&made.id).unwrap();
    let kept: Vec<_> = kept.into_iter().map(|song| song.id).collect();
    assert_eq!(kept, came.ids);
    library.delete_playlist(&made.id).unwrap();
}

/// Puts the graph back however the test ends.
struct Graph {
    path: String,
    bytes: Vec<u8>,
}

impl Graph {
    fn take() -> Graph {
        let path = var(GRAPH_VAR);
        let bytes = fs::read(&path).unwrap();
        Graph { path, bytes }
    }

    /// The plugin's open of a pipe nobody writes to never returns.
    fn stall(&self) {
        fs::remove_file(&self.path).unwrap();
        let made = Command::new("mkfifo").arg(&self.path).status().unwrap();
        assert!(made.success());
    }
}

impl Drop for Graph {
    fn drop(&mut self) {
        // A pipe would take the bytes and wait for a reader.
        let _ = fs::remove_file(&self.path);
        let _ = fs::write(&self.path, &self.bytes);
    }
}

#[test]
#[ignore = "needs a Navidrome with Musicgraph: tools/navidrome.sh way"]
fn a_plugin_that_fails_or_hangs_is_said_and_klang_goes_on() {
    let (_dir, mut core) = core_for(&var(URL_VAR));
    assert!(connected(&mut core, true));
    let songs = songs(&core.library().unwrap());
    let ends = || (song_end(&songs, "Step 01"), song_end(&songs, "Step 44"));
    let failed = |core: &mut Core| {
        let (from, to) = ends();
        way(core, from, to, 10).outcome
    };
    let graph = Graph::take();

    fs::write(&graph.path, b"no graph").unwrap();
    assert_eq!(failed(&mut core), Outcome::Failed(PLUGIN_FAILED.into()));

    graph.stall();
    assert_eq!(failed(&mut core), Outcome::Failed(TOO_SLOW.into()));

    drop(graph);
    assert_eq!(failed(&mut core), Outcome::Ok);
}
