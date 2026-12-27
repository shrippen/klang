//! A sound card asked for on the session bus before it is opened alone, the
//! `org.freedesktop.ReserveDevice1` protocol (git.0pointer.net/reserve.git, reserve.txt).
//! The only place the engine speaks D-Bus.
//!
//! ```text
//!  WirePlumber holds Audio2 ◀── RequestRelease(10) ── klang
//!              gives it up  ──▶ true; klang takes the name, then opens the card
//!  klang holds Audio2       ◀── RequestRelease(higher) ── another
//!              closes the card, then ──▶ true
//! ```

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use zbus::connection::Builder;
use zbus::export::futures_core::Stream;
use zbus::fdo::RequestNameFlags;
use zbus::message::Type;
use zbus::object_server::{ResponseDispatchListener, ResponseDispatchNotifier};
use zbus::{Connection, MatchRule, MessageStream, interface};

/// The longest asking for a card takes.
const RESERVE_LIMIT: Duration = Duration::from_secs(2);
/// The longest one who asks for our card waits for it to close.
const CLOSE_LIMIT: Duration = Duration::from_secs(1);
/// Ours among the programs asking: above a sound server (-20), as a player the person
/// told to take the card.
const PRIORITY: i32 = 10;
const APPLICATION: &str = "klang";
const SERVICE: &str = "org.freedesktop.ReserveDevice1";
const OBJECT: &str = "/org/freedesktop/ReserveDevice1";
const BUS: &str = "org.freedesktop.DBus";

/// Another program keeps the card, or the bus does not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused;

/// The card `Audio<n>` is ours until this is dropped: drop it after the device is closed.
pub(crate) struct Reserved {
    bus: Connection,
    card: u32,
    name: String,
    wanted_back: Arc<Back>,
    /// Dropped to say the device is closed.
    closed: Option<Sender<()>>,
}

/// What the bus tells while the card is ours.
#[derive(Default)]
struct Back {
    asked: AtomicBool,
    /// Fires once the yes to a `RequestRelease` is on its way.
    answer: Mutex<Option<ResponseDispatchListener>>,
}

/// Our side of the protocol, for others to call.
struct Holder {
    device: String,
    back: Arc<Back>,
    closed: Receiver<()>,
}

#[interface(name = "org.freedesktop.ReserveDevice1")]
impl Holder {
    /// Answers once the device is closed: the caller opens it right after.
    fn request_release(&self, priority: i32) -> (bool, ResponseDispatchNotifier<()>) {
        let (notifier, listener) = ResponseDispatchNotifier::new(());
        if priority <= PRIORITY {
            return (false, notifier);
        }
        if let Ok(mut answer) = self.back.answer.lock() {
            *answer = Some(listener);
        }
        self.back.asked.store(true, Ordering::Release);
        let closed = self.closed.recv_timeout(CLOSE_LIMIT);
        (closed == Err(RecvTimeoutError::Disconnected), notifier)
    }

    #[zbus(property)]
    fn priority(&self) -> i32 {
        PRIORITY
    }

    #[zbus(property)]
    fn application_name(&self) -> &str {
        APPLICATION
    }

    #[zbus(property)]
    fn application_device_name(&self) -> &str {
        &self.device
    }
}

impl Reserved {
    /// Asks on the session bus. `None`: there is no bus to ask, so nothing to respect.
    pub(crate) fn take(card: u32) -> Result<Option<Reserved>, Refused> {
        Reserved::take_on(Builder::session, card)
    }

    /// [`Reserved::take`] on the bus `to` leads to, in [`RESERVE_LIMIT`] at most: beside
    /// the caller, who gives up then. A card got too late is dropped, so given back.
    fn take_on(
        to: impl FnOnce() -> Builder<'static> + Send + 'static,
        card: u32,
    ) -> Result<Option<Reserved>, Refused> {
        let (done, got) = crossbeam_channel::bounded(1);
        std::thread::Builder::new()
            .name("klang-reserve".into())
            .spawn(move || {
                let _ = done.send(zbus::block_on(acquire(to(), card)));
            })
            .map_err(|_| Refused)?;

        let got = got.recv_timeout(RESERVE_LIMIT).map_err(|_| Refused)?;
        got.map_err(|why| {
            log::warn!("reserving the sound card: {why}");
            Refused
        })
    }

    pub(crate) fn card(&self) -> u32 {
        self.card
    }

    /// Another program waits for the card.
    pub(crate) fn asked_back(&self) -> bool {
        self.wanted_back.asked.load(Ordering::Acquire)
    }
}

impl Drop for Reserved {
    fn drop(&mut self) {
        // A waiting `RequestRelease` answers now; its yes goes out before we leave.
        self.closed = None;
        let answer = self
            .wanted_back
            .answer
            .lock()
            .ok()
            .and_then(|mut a| a.take());
        if let Some(answer) = answer {
            zbus::block_on(answer);
        }
        // Fails only without a bus, and then nobody holds the name anyway.
        let _ = zbus::block_on(self.bus.release_name(self.name.as_str()));
    }
}

/// The protocol's taking side. `Ok(None)`: no bus.
async fn acquire(to: Builder<'_>, card: u32) -> zbus::Result<Option<Reserved>> {
    let name = format!("{SERVICE}.Audio{card}");
    let path = format!("{OBJECT}/Audio{card}");
    let back = Arc::new(Back::default());
    let (closed, closing) = crossbeam_channel::bounded(0);
    let holder = Holder {
        device: format!("hw:{card}"),
        back: back.clone(),
        closed: closing,
    };

    // Served before the name is ours, so no call finds nothing.
    let to = to
        .method_timeout(RESERVE_LIMIT)
        .serve_at(path.as_str(), holder);
    let bus = match to.build().await {
        Ok(bus) => bus,
        Err(why) => {
            log::info!("no session bus to reserve the sound card on: {why}");
            return Ok(None);
        }
    };
    let lost = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(BUS)
        .interface(BUS)
        .member("NameLost")
        .add_arg(name.as_str())
        .build()?;
    let lost = MessageStream::for_match_rule(lost, &bus, None).await?;
    claim(&bus, &name, &path).await?;
    watch(lost, back.clone())?;

    Ok(Some(Reserved {
        bus,
        card,
        name,
        wanted_back: back,
        closed: Some(closed),
    }))
}

/// Takes the name, asking who holds it to let go first.
async fn claim(bus: &Connection, name: &str, path: &str) -> zbus::Result<()> {
    let flags = RequestNameFlags::DO_NOT_QUEUE | RequestNameFlags::ALLOW_REPLACEMENT;
    match bus.request_name_with_flags(name, flags).await {
        Err(zbus::Error::NameTaken) => {}
        taken => return taken.map(drop),
    }

    let reply = bus
        .call_method(Some(name), path, Some(SERVICE), "RequestRelease", &PRIORITY)
        .await?;
    if !reply.body().deserialize::<bool>()? {
        return Err(zbus::Error::NameTaken);
    }
    let flags = flags | RequestNameFlags::REPLACE_EXISTING;
    bus.request_name_with_flags(name, flags).await.map(drop)
}

/// The name can be taken without asking: then the card is wanted back too. Ends with the
/// next loss of the name, our own release included.
fn watch(mut lost: MessageStream, back: Arc<Back>) -> zbus::Result<()> {
    std::thread::Builder::new()
        .name("klang-reserved".into())
        .spawn(move || {
            let told = zbus::block_on(poll_fn(|context| Pin::new(&mut lost).poll_next(context)));
            // None or an error: the bus ended, nobody asks.
            if let Some(Ok(_)) = told {
                back.asked.store(true, Ordering::Release);
            }
        })?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
