use std::net::TcpListener;
use std::time::{Duration, Instant};

use klang_player::{KeyStore, PRESET_NAME, Pack};
use klang_wire::{Collection, Live, Property, Update};
use serde_json::Value;

use super::super::Core;

/// A core whose collection comes from `url`, and its folder.
fn core(url: String) -> (Core, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    core.presets.from = vec![Pack {
        url,
        to: "presets",
        keep: &["milk"],
        sha256: String::new(),
    }];
    core.presets.home = dir.path().join("milkdrop");
    (core, dir)
}

/// The next word on the presets whose state is `wanted`, waited for at most `within`.
fn until(core: &mut Core, wanted: &str, within: Duration) -> Value {
    let end = Instant::now() + within;
    while Instant::now() < end {
        for update in core.poll() {
            let Update::Set { property, value } = update else {
                continue;
            };
            if property != Property::Player(Live::Presets) {
                continue;
            }
            let told: Value = serde_json::from_str(value.text()).unwrap();
            if told["state"] == wanted {
                return told;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no {wanted}");
}

const SOON: Duration = Duration::from_secs(2);
const AT_LAST: Duration = Duration::from_secs(60);

#[test]
fn a_fetch_that_fails_says_why() {
    let (mut core, _dir) = core("http://127.0.0.1:1/p".into());
    core.collection(Collection::Fetch);
    let told = until(&mut core, "failed", AT_LAST);
    assert_eq!(told["why"], "unreachable");
}

#[test]
fn what_is_there_is_named_each_time_it_is_asked_for() {
    let (mut core, dir) = core("http://127.0.0.1:1/p".into());
    let folder = dir
        .path()
        .join("milkdrop")
        .join(PRESET_NAME)
        .join("presets");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.milk"), "a").unwrap();

    core.collection(Collection::Fetch);
    let first = until(&mut core, "done", AT_LAST);
    assert_eq!(first["why"], "there");
    assert_eq!(first["folder"], folder.to_str().unwrap());

    // told anew, or the window would not choose it a second time
    core.collection(Collection::Fetch);
    let second = until(&mut core, "done", AT_LAST);
    assert_ne!(first["run"], second["run"]);
}

/// A connection that hangs is noticed only at its time limit: the word comes before.
#[test]
fn a_hanging_fetch_is_stopped_at_once_and_can_be_asked_again() {
    // accepts, and answers nothing
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/p", server.local_addr().unwrap());
    let (mut core, _dir) = core(url);

    core.collection(Collection::Fetch);
    until(&mut core, "loading", AT_LAST);
    core.collection(Collection::Stop);
    until(&mut core, "stopped", SOON);

    core.collection(Collection::Fetch);
    until(&mut core, "loading", SOON);
    drop(server);
}

/// The demo's presets never land in the person's data.
#[cfg(feature = "demo")]
#[test]
fn the_demo_fetches_into_its_own_cache() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::scratch(dir.path(), super::super::Scratch::Demo);

    assert_eq!(core.preset_home(), core.cache_dir().join("milkdrop"));
}
