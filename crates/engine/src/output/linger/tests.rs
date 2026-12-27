//! On a bus of the test's own and a made-up `/proc/asound`, never the machine's.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use zbus::Connection;

use super::super::exclusive::{hand_back, still_ours};
use super::*;
use crate::reserve::tests::{Bus, CARD, ask_release, owner, wait};

const RUNNING: &str = "state: RUNNING\nowner_pid   : 1\n";
const CLOSED: &str = "closed\n";

/// A card with a second playback device, a capture one and its `status` files.
struct Proc {
    dir: PathBuf,
}

impl Proc {
    fn new(test: &str) -> Proc {
        let dir = crate::testwav::dir(test);
        let made = Proc { dir };
        made.set("pcm0p/sub0", CLOSED);
        made.set("pcm1p/sub0", CLOSED);
        // A microphone in use keeps no output busy.
        made.set("pcm0c/sub0", RUNNING);
        made
    }

    fn set(&self, sub: &str, status: &str) {
        let dir = self.dir.join(format!("card{CARD}")).join(sub);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("status"), status).unwrap();
    }

    fn lingering(&self) -> Lingering {
        Lingering::over(self.dir.clone())
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Card [`CARD`] reserved and given back while `proc` has it busy.
fn given_back_busy(bus: &Bus, proc: &Proc) -> (Lingering, Connection) {
    proc.set("pcm1p/sub0", RUNNING);
    let mut lingering = proc.lingering();
    hand_back(bus.take().unwrap(), &mut lingering);
    (lingering, bus.client())
}

/// Long enough for several looks at the card.
fn looks() {
    std::thread::sleep(Duration::from_millis(1300));
}

#[test]
fn a_busy_card_is_held_until_it_is_free() {
    let bus = Bus::start("linger-busy");
    let proc = Proc::new("linger-busy-proc");
    let began = Instant::now();
    let (_lingering, client) = given_back_busy(&bus, &proc);
    // Nobody waits for the sound server: it does not get the card yet.
    assert!(began.elapsed() < Duration::from_millis(500));

    looks();
    assert!(owner(&client).is_some(), "given back while busy");
    proc.set("pcm1p/sub0", CLOSED);
    wait("the release", || owner(&client).is_none());
}

#[test]
fn a_free_card_is_given_back_at_once() {
    let bus = Bus::start("linger-free");
    let proc = Proc::new("linger-free-proc");
    let mut lingering = proc.lingering();
    let client = bus.client();
    hand_back(bus.take().unwrap(), &mut lingering);
    assert_eq!(owner(&client), None);
}

/// Asked for anew, klang would turn down its own request: the same one is used.
#[test]
fn the_card_asked_for_again_keeps_its_reservation() {
    let bus = Bus::start("linger-again");
    let proc = Proc::new("linger-again-proc");
    let (mut lingering, client) = given_back_busy(&bus, &proc);
    let ours = owner(&client);

    assert!(still_ours(None, CARD + 1, &mut lingering).is_none());
    let again = still_ours(None, CARD, &mut lingering).expect("the one held");
    assert_eq!(owner(&client), ours);
    // It is the output's now: a free card does not end it.
    proc.set("pcm1p/sub0", CLOSED);
    looks();
    assert_eq!(owner(&client), ours);
    drop(again);
}

#[test]
fn a_higher_request_gets_a_busy_card_at_once() {
    let bus = Bus::start("linger-higher");
    let proc = Proc::new("linger-higher-proc");
    let (mut lingering, client) = given_back_busy(&bus, &proc);

    assert!(ask_release(&client, 11), "not given up");
    wait("the release", || owner(&client).is_none());
    assert!(still_ours(None, CARD, &mut lingering).is_none());
}

#[test]
fn the_end_lets_go_of_a_busy_card() {
    let bus = Bus::start("linger-end");
    let proc = Proc::new("linger-end-proc");
    let (lingering, client) = given_back_busy(&bus, &proc);
    assert!(owner(&client).is_some());

    drop(lingering);
    assert_eq!(owner(&client), None);
}

#[test]
fn only_closed_playback_streams_make_a_card_free() {
    let proc = Proc::new("linger-status");
    let free = |dir: &Path, card| is_free(dir, card);
    assert!(free(&proc.dir, CARD));
    proc.set("pcm1p/sub1", "state: OPEN\n");
    assert!(!free(&proc.dir, CARD));
    // Pulled out: nothing to wait for.
    assert!(free(&proc.dir, CARD + 1));
}
