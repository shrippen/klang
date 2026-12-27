//! Exclusive output through the real player, on the silent device: it is no card, so it
//! is shared and the status says why. No card is opened or asked for.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use klang_player::{
    Denied, Library, NotAlone, OutputSharing, Player, Settings, SettingsCell, Sharing, Status,
};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(30);

fn until(player: &Player, done: impl Fn(&Status) -> bool) -> Status {
    let start = Instant::now();
    loop {
        let status = player.status();
        if done(&status) {
            return status;
        }
        assert!(start.elapsed() < PATIENCE, "stuck at {:?}", status.output);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn asks(sharing: OutputSharing) -> Settings {
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    settings.output.sharing = sharing;
    settings
}

fn player(dir: &Path, sharing: OutputSharing) -> Player {
    let silent = klang_player::devices().iter().any(|d| d.id == SILENT);
    assert!(silent, "no {SILENT} device: the test would be heard");
    let library = Library::demo(Path::new(WORLD), dir).unwrap();
    let cell = SettingsCell::new(asks(sharing));
    Player::with_library(cell, library, dir.to_path_buf()).unwrap()
}

fn dir(name: &str) -> PathBuf {
    let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let dir = base.join(format!("klang-alone-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const NO_CARD: Option<NotAlone> = Some(NotAlone::Denied(Denied::NoCard));

fn shares(status: &Status) -> bool {
    status.output.as_ref().is_some_and(|o| o.sharing == Sharing::Shared)
}

#[test]
fn a_device_that_is_no_card_is_shared_and_says_why_from_the_start() {
    let dir = dir("start");
    let player = player(&dir, OutputSharing::Exclusive);
    let status = until(&player, |status| status.not_alone.is_some());
    assert!(shares(&status));
    assert_eq!(status.not_alone, NO_CARD);

    // Asked again, the same answer.
    player.reopen_output();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(player.status().not_alone, NO_CARD);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn switching_it_on_and_off_applies_at_once() {
    let dir = dir("switch");
    let player = player(&dir, OutputSharing::Shared);
    let status = until(&player, shares);
    assert_eq!(status.not_alone, None);

    player.set(asks(OutputSharing::Exclusive));
    let status = until(&player, |status| status.not_alone.is_some());
    assert!(shares(&status));

    player.set(asks(OutputSharing::Shared));
    until(&player, |status| status.not_alone.is_none());
    let _ = std::fs::remove_dir_all(dir);
}
