//! Over a pair of sockets instead of the session bus: no test shows up in the panel.

use std::os::unix::net::UnixStream;
use std::time::Duration;

use zbus::{Guid, OwnedVariant, Proxy};

use klang_wire::Show;

use super::*;

fn track(path: &str) -> Track {
    Track {
        path: path.into(),
        title: "Ebbe".into(),
        artist: "Theo".into(),
        length_s: 184.0,
        ..Track::default()
    }
}

fn playing(path: &str, position_s: f64) -> Now {
    Now {
        playing: Playing::Yes,
        track: Some(track(path)),
        position_s,
        can_skip: true,
        ..Now::default()
    }
}

/// klang's end and a client's, joined without a bus.
async fn joined(heard: &Arc<Mutex<Heard>>, ask: &Sender<Wish>) -> (Connection, Connection) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let client =
        std::thread::spawn(|| zbus::block_on(Builder::unix_stream(theirs).p2p().build()).unwrap());
    let server = Builder::unix_stream(ours).server(Guid::generate()).p2p();
    let server = with_faces(server, heard, ask).await.unwrap();
    (server, client.join().unwrap())
}

async fn face<'a>(client: &Connection, name: &'a str) -> Proxy<'a> {
    Proxy::new(client, "org.klang.Test", PATH, name)
        .await
        .unwrap()
}

#[test]
fn a_client_reads_the_song_and_presses_the_keys() {
    zbus::block_on(async {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let (ask, wishes) = channel();
        let (_server, client) = joined(&heard, &ask).await;
        lock(&heard).replace(playing("/org/shrippen/klang/entry/7", 12.0));

        let player = face(&client, "org.mpris.MediaPlayer2.Player").await;
        let status: String = player.get_property("PlaybackStatus").await.unwrap();
        assert_eq!(status, "Playing");
        let position: i64 = player.get_property("Position").await.unwrap();
        assert!((12_000_000..14_000_000).contains(&position), "{position}");
        let meta: HashMap<String, OwnedVariant> = player.get_property("Metadata").await.unwrap();
        assert_eq!(*meta["xesam:title"], Variant::from("Ebbe"));
        assert_eq!(*meta["mpris:length"], Variant::from(184_000_000_i64));
        assert!(!meta.contains_key("xesam:album"), "said without knowing");

        for key in ["PlayPause", "Next", "Previous"] {
            player.call_method(key, &()).await.unwrap();
        }
        player.call_method("Seek", &(-5_000_000_i64)).await.unwrap();
        player.set_property("Volume", 0.3).await.unwrap();
        let app = face(&client, "org.mpris.MediaPlayer2").await;
        let entry: String = app.get_property("DesktopEntry").await.unwrap();
        assert_eq!(entry, crate::DESKTOP_ENTRY);
        app.call_method("Raise", &()).await.unwrap();
        let asked: Vec<Wish> = wishes.try_iter().collect();
        assert_eq!(
            asked,
            [
                Wish::PlayPause,
                Wish::Next,
                Wish::Back,
                Wish::SeekBy(-5.0),
                Wish::Volume(0.3),
                Wish::Raise(None, Show::Window)
            ]
        );
    });
}

/// A bus of the test's own; gone with it.
struct Bus {
    daemon: std::process::Child,
    address: String,
}

impl Bus {
    fn start() -> Bus {
        use std::io::BufRead;
        let mut daemon = std::process::Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .arg(format!(
                "--address=unix:abstract=klang-test-{}",
                std::process::id()
            ))
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("dbus-daemon runs");
        let mut address = String::new();
        let out = daemon.stdout.as_mut().unwrap();
        std::io::BufReader::new(out)
            .read_line(&mut address)
            .unwrap();
        Bus {
            daemon,
            address: address.trim().to_string(),
        }
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

/// The keys stay with the klang opened first.
#[test]
fn a_second_klang_leaves_the_first_its_name() {
    let bus = Bus::start();
    zbus::block_on(async {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let (ask, _wishes) = channel();
        let address = bus.address.clone();
        let to = move || Builder::address(address.as_str().to_string().leak() as &'static str);
        let first = join(&to, &heard, &ask).await.unwrap();
        let second = join(&to, &heard, &ask).await.unwrap();

        let names = Proxy::new(
            &first,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        .unwrap();
        for (bus, name) in [
            (&first, NAME.to_string()),
            (&second, format!("{NAME}.instance{}", std::process::id())),
        ] {
            let owner: String = names.call("GetNameOwner", &(name.as_str())).await.unwrap();
            assert_eq!(owner, bus.unique_name().unwrap().as_str(), "{name}");
        }
    });
}

/// The core tells ten times a second; the bus hears only what changed.
#[test]
fn only_changes_and_jumps_are_signalled() {
    let before = Heard {
        now: playing("/a", 10.0),
        at: Instant::now() - Duration::from_secs(3),
        ..Heard::default()
    };
    assert!(!before.jumped(&playing("/a", 13.0)), "playing on");
    assert!(before.jumped(&playing("/a", 60.0)), "a seek");
    assert!(!before.jumped(&playing("/b", 0.1)), "the next song");
    assert!(
        before.jumped(&playing("/b", 63.0)),
        "taken up in its middle"
    );
}

/// After a jump the place stands until it is heard: a client that works it out by itself
/// is told once more where it is when it runs again.
#[test]
fn a_place_that_stood_is_told_once_it_runs() {
    let mut heard = Heard {
        now: playing("/a", 10.0),
        ..Heard::default()
    };
    let mut tell = |now: Now| heard.replace(now.clone()).seeked(&now);
    assert!(!tell(playing("/a", 10.1)), "playing on");
    assert!(tell(playing("/a", 60.0)), "a seek");
    assert!(!tell(playing("/a", 60.0)), "it stands");
    assert!(tell(playing("/a", 60.1)), "it runs");
    assert!(!tell(playing("/a", 60.2)), "once");

    assert!(!tell(playing("/b", 0.0)), "the next song");
    assert!(!tell(playing("/b", 0.0)));
    assert!(tell(playing("/b", 0.1)), "it runs");

    let paused = Now {
        playing: Playing::Paused,
        ..playing("/b", 0.4)
    };
    assert!(!tell(paused.clone()));
    assert!(!tell(playing("/b", 0.4)), "on again, standing");
    assert!(tell(playing("/b", 0.5)), "it runs");
}

#[test]
fn no_track_has_the_path_the_spec_names() {
    let meta = metadata(None);
    assert_eq!(meta.len(), 1);
    let path = ObjectPath::from_static_str_unchecked(NO_TRACK);
    assert_eq!(meta["mpris:trackid"], Variant::from(path));
}

#[test]
fn another_tempo_is_told_set_and_counted() {
    zbus::block_on(async {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let (ask, wishes) = channel();
        let (_server, client) = joined(&heard, &ask).await;
        // Read anew each time: this test changes what is told without a signal.
        let player: Proxy = zbus::proxy::Builder::new(&client)
            .destination("org.klang.Test")
            .path(PATH)
            .interface("org.mpris.MediaPlayer2.Player")
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .unwrap();
        let rate = async |name: &str| player.get_property::<f64>(name).await.unwrap();

        let now = playing("/org/shrippen/klang/entry/7", 12.0);
        lock(&heard).replace(Now {
            rate: Some(1.5),
            ..now
        });
        let ends = (rate("MinimumRate").await, rate("MaximumRate").await);
        assert_eq!((rate("Rate").await, ends), (1.5, (0.5, 2.0)));

        // The position runs at the rate.
        lock(&heard).at -= Duration::from_secs(10);
        let position: i64 = player.get_property("Position").await.unwrap();
        assert!((27_000_000..28_000_000).contains(&position), "{position}");

        player.set_property("Rate", 0.75).await.unwrap();
        player.set_property("Rate", 0.0).await.unwrap();
        let asked: Vec<Wish> = wishes.try_iter().collect();
        assert_eq!(asked, [Wish::Rate(0.75), Wish::Pause]);

        lock(&heard).replace(playing("/org/shrippen/klang/entry/7", 0.0));
        let ends = (rate("MinimumRate").await, rate("MaximumRate").await);
        assert_eq!((rate("Rate").await, ends), (1.0, (1.0, 1.0)));
    });
}

/// A panel keeps what it read until the signal says otherwise.
#[test]
fn another_tempo_is_signalled() {
    zbus::block_on(async {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let (ask, _wishes) = channel();
        let (server, client) = joined(&heard, &ask).await;
        let face = server
            .object_server()
            .interface::<_, PlayerFace>(PATH)
            .await
            .unwrap();
        let mut told = zbus::MessageStream::from(&client);

        let before = lock(&heard).replace(playing("/a", 0.0));
        let now = Now {
            rate: Some(1.5),
            ..playing("/a", 0.0)
        };
        lock(&heard).replace(now.clone());
        signal(&face, &before, &now).await.unwrap();
        // The end of what is read: a signal of its own.
        let to = face.signal_emitter();
        PlayerFace::seeked(to, 0).await.unwrap();

        let mut names = Vec::new();
        while let Some(Ok(message)) = next(&mut told).await {
            let header = message.header();
            if header.member().is_some_and(|m| m.as_str() == "Seeked") {
                break;
            }
            type Changed = (String, HashMap<String, OwnedVariant>, Vec<String>);
            if let Ok((_, changed, _)) = message.body().deserialize::<Changed>() {
                names.extend(changed.into_keys());
            }
        }
        assert!(names.iter().any(|name| name == "Rate"), "{names:?}");
    });
}

/// The next message of `stream`.
async fn next(stream: &mut zbus::MessageStream) -> Option<zbus::Result<zbus::Message>> {
    use zbus::export::futures_core::Stream;
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}
