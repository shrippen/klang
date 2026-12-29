//! Against a bus of its own (`dbus-daemon` in a test folder), never the session's.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::{Connection, interface};

use super::*;

/// The card every test asks for.
pub(crate) const CARD: u32 = 2;

const NAME: &str = "org.freedesktop.ReserveDevice1.Audio2";
const PATH: &str = "/org/freedesktop/ReserveDevice1/Audio2";
const IFACE: &str = "org.freedesktop.ReserveDevice1";

pub(crate) struct Bus {
    daemon: Child,
    address: String,
    _dir: tempfile::TempDir,
}

impl Bus {
    pub(crate) fn start() -> Bus {
        Bus::start_in(&std::env::temp_dir())
    }

    fn start_in(folder: &std::path::Path) -> Bus {
        let dir = tempfile::tempdir_in(folder).unwrap();
        let config = dir.path().join("bus.conf");
        // Abstract: no file, so a long `TMPDIR` does not count. Named after the folder.
        let name = dir.path().file_name().unwrap().to_string_lossy();
        let listen = format!("<listen>unix:abstract=klang-test-{name}</listen>");
        let policy = r#"<policy context="default"><allow own="*"/>
            <allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/></policy>"#;
        let text = format!("<busconfig><type>session</type>{listen}{policy}</busconfig>");
        std::fs::write(&config, text).unwrap();

        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_string();
        Bus {
            daemon,
            address,
            _dir: dir,
        }
    }

    fn to(&self) -> impl FnOnce() -> Builder<'static> + Send + 'static {
        let address = self.address.clone();
        move || Builder::address(address.as_str())
    }

    pub(crate) fn take(&self) -> Result<Option<Reserved>, Refused> {
        Reserved::take_on(self.to(), CARD)
    }

    pub(crate) fn client(&self) -> Connection {
        zbus::block_on(self.to()().build()).unwrap()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

/// How the made-up holder answers.
#[derive(Clone, Copy)]
enum Answer {
    Gives,
    Refuses,
    Nothing,
}

struct Holder {
    answer: Answer,
    asked: crossbeam_channel::Sender<i32>,
}

#[interface(name = "org.freedesktop.ReserveDevice1")]
impl Holder {
    async fn request_release(&self, priority: i32) -> bool {
        let _ = self.asked.send(priority);
        match self.answer {
            Answer::Gives => true,
            Answer::Refuses => false,
            Answer::Nothing => std::future::pending().await,
        }
    }
}

/// A program holding the card, as WirePlumber does.
fn held(bus: &Bus, answer: Answer) -> (Connection, crossbeam_channel::Receiver<i32>) {
    let (asked, heard) = crossbeam_channel::unbounded();
    let holder = Holder { answer, asked };
    let held = zbus::block_on(async {
        let held = bus.to()().serve_at(PATH, holder).build().await?;
        held.request_name_with_flags(NAME, RequestNameFlags::ALLOW_REPLACEMENT)
            .await?;
        zbus::Result::Ok(held)
    });
    (held.unwrap(), heard)
}

/// Who owns the name; none: nobody.
pub(crate) fn owner(client: &Connection) -> Option<String> {
    let reply = zbus::block_on(client.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "GetNameOwner",
        &NAME,
    ));
    reply.ok()?.body().deserialize().ok()
}

pub(crate) fn ask_release(client: &Connection, priority: i32) -> bool {
    let reply = zbus::block_on(client.call_method(
        Some(NAME),
        PATH,
        Some(IFACE),
        "RequestRelease",
        &priority,
    ));
    reply.unwrap().body().deserialize().unwrap()
}

fn property<T>(client: &Connection, name: &str) -> T
where
    T: TryFrom<zbus::zvariant::OwnedVariant>,
    T::Error: std::fmt::Debug,
{
    let reply = zbus::block_on(client.call_method(
        Some(NAME),
        PATH,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(IFACE, name),
    ));
    let value: zbus::zvariant::OwnedVariant = reply.unwrap().body().deserialize().unwrap();
    T::try_from(value).unwrap()
}

/// Until `done`, 5 s at most.
pub(crate) fn wait(what: &str, done: impl Fn() -> bool) {
    let limit = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < limit, "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_free_card_is_taken_and_given_back_on_drop() {
    let bus = Bus::start();
    let client = bus.client();

    let reserved = bus.take().unwrap().expect("a bus");
    assert!(owner(&client).is_some(), "nobody holds it");
    assert_eq!(property::<i32>(&client, "Priority"), 10);
    assert_eq!(property::<String>(&client, "ApplicationName"), "klang");
    assert_eq!(property::<String>(&client, "ApplicationDeviceName"), "hw:2");
    assert!(!reserved.asked_back());
    drop(reserved);
    wait("the release", || owner(&client).is_none());
}

#[test]
fn a_holder_that_gives_way_is_replaced() {
    let bus = Bus::start();
    let (holder, asked) = held(&bus, Answer::Gives);
    let client = bus.client();

    let _reserved = bus.take().unwrap().expect("a bus");
    assert_eq!(asked.try_recv(), Ok(10));
    let ours = owner(&client).expect("an owner");
    assert_ne!(ours, holder.unique_name().unwrap().as_str());
}

#[test]
fn a_holder_that_refuses_keeps_it() {
    let bus = Bus::start();
    let (holder, _asked) = held(&bus, Answer::Refuses);
    let client = bus.client();

    assert_eq!(bus.take().err(), Some(Refused));
    let theirs = owner(&client).expect("an owner");
    assert_eq!(theirs, holder.unique_name().unwrap().as_str());
}

#[test]
fn a_silent_holder_is_not_waited_for_long() {
    let bus = Bus::start();
    let (_holder, _asked) = held(&bus, Answer::Nothing);

    let began = Instant::now();
    assert_eq!(bus.take().err(), Some(Refused));
    assert!(began.elapsed() < Duration::from_millis(2500));
}

#[test]
fn a_higher_request_is_answered_once_the_card_is_free() {
    let bus = Bus::start();
    let reserved = bus.take().unwrap().expect("a bus");
    let client = bus.client();

    let asking = std::thread::spawn(move || ask_release(&client, 11));
    wait("the request", || reserved.asked_back());
    std::thread::sleep(Duration::from_millis(100));
    assert!(!asking.is_finished(), "answered with the card still open");
    drop(reserved);
    assert!(asking.join().unwrap());
}

#[test]
fn a_request_no_higher_is_turned_down() {
    let bus = Bus::start();
    let reserved = bus.take().unwrap().expect("a bus");
    let client = bus.client();

    assert!(!ask_release(&client, 10));
    assert!(!ask_release(&client, -20));
    assert!(!reserved.asked_back());
}

#[test]
fn a_name_taken_without_asking_counts_too() {
    let bus = Bus::start();
    let reserved = bus.take().unwrap().expect("a bus");
    let other = bus.client();

    let flags = RequestNameFlags::REPLACE_EXISTING | RequestNameFlags::DO_NOT_QUEUE;
    let reply = zbus::block_on(other.request_name_with_flags(NAME, flags)).unwrap();
    assert_eq!(reply, RequestNameReply::PrimaryOwner);
    wait("the loss", || reserved.asked_back());
}

/// Nobody asks for the card then: it plays on.
#[test]
fn a_bus_that_ends_does_not_ask_for_the_card() {
    let mut bus = Bus::start();
    let reserved = bus.take().unwrap().expect("a bus");

    bus.daemon.kill().unwrap();
    bus.daemon.wait().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!reserved.asked_back());
}

/// A socket's path holds some 100 bytes, `TMPDIR` alone may be longer.
#[test]
fn the_test_bus_starts_in_a_deep_folder() {
    let outer = tempfile::tempdir().unwrap();
    let deep = outer.path().join("d".repeat(120));
    std::fs::create_dir(&deep).unwrap();

    let bus = Bus::start_in(&deep);

    assert!(bus.take().unwrap().is_some());
}

#[test]
fn without_a_bus_there_is_nothing_to_ask() {
    let gone = || Builder::address("unix:path=/nonexistent/klang-bus");
    assert!(Reserved::take_on(gone, CARD).unwrap().is_none());
}
