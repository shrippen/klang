//! Over a pair of sockets instead of the session bus: no test shows up in the panel.

use std::os::unix::net::UnixStream;
use std::time::Duration;

use zbus::{Guid, OwnedVariant, Proxy};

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
        face(&client, "org.mpris.MediaPlayer2")
            .await
            .call_method("Raise", &())
            .await
            .unwrap();
        let asked: Vec<Wish> = wishes.try_iter().collect();
        assert_eq!(
            asked,
            [
                Wish::PlayPause,
                Wish::Next,
                Wish::Back,
                Wish::SeekBy(-5.0),
                Wish::Volume(0.3),
                Wish::Raise
            ]
        );
    });
}

/// The core tells ten times a second; the bus hears only what changed.
#[test]
fn only_changes_and_jumps_are_signalled() {
    let before = Heard {
        now: playing("/a", 10.0),
        at: Instant::now() - Duration::from_secs(3),
    };
    assert!(!before.jumped(&playing("/a", 13.0)), "playing on");
    assert!(before.jumped(&playing("/a", 60.0)), "a seek");
    assert!(!before.jumped(&playing("/b", 0.1)), "the next song");
    assert!(
        before.jumped(&playing("/b", 63.0)),
        "taken up in its middle"
    );
}

#[test]
fn no_track_has_the_path_the_spec_names() {
    let meta = metadata(None);
    assert_eq!(meta.len(), 1);
    let path = ObjectPath::from_static_str_unchecked(NO_TRACK);
    assert_eq!(meta["mpris:trackid"], Variant::from(path));
}
