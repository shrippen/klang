use std::net::TcpListener;
use std::time::{Duration, Instant};

use klang_player::{KeyStore, Pack};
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

/// The next word on the presets whose state is `wanted`.
fn until(core: &mut Core, wanted: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(60);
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

#[test]
fn a_fetch_that_fails_says_why() {
    let (mut core, dir) = core("http://127.0.0.1:1/p".into());
    core.collection(Collection::Fetch);
    let told = until(&mut core, "failed");
    assert_eq!(told["why"], "unreachable");
    let folder = dir.path().join("milkdrop/presets");
    assert_eq!(told["folder"], folder.to_str().unwrap());
}

#[test]
fn a_fetch_is_stopped_and_can_be_asked_again() {
    // answers nothing until it is dropped
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/p", server.local_addr().unwrap());
    let (mut core, _dir) = core(url);

    core.collection(Collection::Fetch);
    until(&mut core, "loading");
    core.collection(Collection::Stop);
    until(&mut core, "stopping");
    drop(server);
    until(&mut core, "stopped");

    core.collection(Collection::Fetch);
    until(&mut core, "failed");
}
