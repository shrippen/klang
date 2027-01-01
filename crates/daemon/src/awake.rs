//! Keeps the screen saver and dimming away over the session bus
//! (`org.freedesktop.ScreenSaver`). Knows D-Bus and nothing of the player.
//!
//! ```text
//!   Core ── tell(Wake) ──▶ thread "awake" ──▶ Inhibit ─ cookie ─▶ UnInhibit
//! ```
//!
//! Without a session bus or such a service nothing happens but a line in the log. The
//! desktop also frees the screen when klangd leaves the bus.

use zbus::{Connection, Proxy};

const APP_NAME: &str = "klang";
const REASON: &str = "Music in full screen";
const SERVICE: &str = "org.freedesktop.ScreenSaver";
const PATH: &str = "/org/freedesktop/ScreenSaver";

/// What the screen is to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Wake {
    /// Stay on.
    Held,
    /// As the desktop likes.
    #[default]
    Free,
}

/// Where the wishes go: the bus, or in tests a channel.
pub(crate) struct Saver {
    wishes: async_channel::Sender<Wake>,
}

impl Saver {
    /// Goes on the bus in the background: nobody waits for the desktop.
    pub(crate) fn open() -> Saver {
        let (wishes, told) = async_channel::unbounded();
        let run = move || {
            let served = async { serve(Connection::session().await?, told).await };
            if let Err(why) = zbus::block_on(served) {
                log::warn!("the screen saver is not held off: {why}");
            }
        };
        if let Err(why) = std::thread::Builder::new().name("awake".into()).spawn(run) {
            log::warn!("the screen saver is not held off: {why}");
        }
        Saver { wishes }
    }

    /// On no bus: what the core asks comes out at the other end.
    #[cfg(test)]
    pub(crate) fn unplugged() -> (Saver, async_channel::Receiver<Wake>) {
        let (wishes, told) = async_channel::unbounded();
        (Saver { wishes }, told)
    }

    pub(crate) fn tell(&self, wake: Wake) {
        // Fails only once the thread gave up, which it logged.
        let _ = self.wishes.try_send(wake);
    }
}

async fn serve(bus: Connection, told: async_channel::Receiver<Wake>) -> zbus::Result<()> {
    let saver = Proxy::new(&bus, SERVICE, PATH, SERVICE).await?;
    // Of the inhibition that holds.
    let mut cookie = None;
    let mut logged = false;
    while let Ok(wake) = told.recv().await {
        match (wake, cookie) {
            (Wake::Held, None) => {
                let asked: zbus::Result<u32> = saver.call("Inhibit", &(APP_NAME, REASON)).await;
                match asked {
                    Ok(given) => cookie = Some(given),
                    // Once: every pause and play would say it again.
                    Err(why) if !logged => {
                        logged = true;
                        log::warn!("the screen saver is not held off: {why}");
                    }
                    Err(_) => {}
                }
            }
            (Wake::Free, Some(given)) => {
                release(&saver, given).await;
                cookie = None;
            }
            _ => {}
        }
    }
    if let Some(given) = cookie {
        release(&saver, given).await;
    }
    Ok(())
}

async fn release(saver: &Proxy<'_>, cookie: u32) {
    let released: zbus::Result<()> = saver.call("UnInhibit", &cookie).await;
    if let Err(why) = released {
        log::debug!("the screen saver was not released: {why}");
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex};

    use zbus::connection::Builder;
    use zbus::{Guid, fdo, interface};

    use super::*;

    /// What the fake screen saver was asked.
    #[derive(Debug, PartialEq)]
    enum Call {
        Inhibit(String),
        UnInhibit(u32),
    }

    #[derive(Clone, Default)]
    struct Server {
        calls: Arc<Mutex<Vec<Call>>>,
        refuses: bool,
    }

    #[interface(name = "org.freedesktop.ScreenSaver")]
    impl Server {
        fn inhibit(&self, app: String, _reason: String) -> fdo::Result<u32> {
            let mut calls = self.calls.lock().unwrap();
            calls.push(Call::Inhibit(app));
            if self.refuses {
                return Err(fdo::Error::Failed("no".into()));
            }
            Ok(calls.len() as u32)
        }

        #[zbus(name = "UnInhibit")]
        fn un_inhibit(&self, cookie: u32) {
            self.calls.lock().unwrap().push(Call::UnInhibit(cookie));
        }
    }

    /// What `server` hears of these wishes and of klangd's end, over a pair of sockets.
    fn calls(server: Server, wishes: &[Wake]) -> Vec<Call> {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let fake = server.clone();
        let far = std::thread::spawn(move || {
            let build = Builder::unix_stream(theirs)
                .server(Guid::generate())
                .p2p()
                .serve_at(PATH, fake)
                .build();
            zbus::block_on(build).unwrap()
        });
        let bus = zbus::block_on(Builder::unix_stream(ours).p2p().build()).unwrap();
        let _far = far.join().unwrap();

        let (send, told) = async_channel::unbounded();
        for wish in wishes {
            send.try_send(*wish).unwrap();
        }
        drop(send);
        zbus::block_on(serve(bus, told)).unwrap();
        std::mem::take(&mut server.calls.lock().unwrap())
    }

    fn inhibit() -> Call {
        Call::Inhibit(APP_NAME.into())
    }

    #[test]
    fn one_inhibition_at_a_time_released_by_its_cookie() {
        let wishes = [Wake::Free, Wake::Held, Wake::Held, Wake::Free, Wake::Free];
        let asked = calls(Server::default(), &wishes);
        assert_eq!(asked, [inhibit(), Call::UnInhibit(1)]);
    }

    #[test]
    fn the_end_releases() {
        let asked = calls(Server::default(), &[Wake::Held]);
        assert_eq!(asked, [inhibit(), Call::UnInhibit(1)]);
    }

    #[test]
    fn a_refusal_leaves_nothing_to_release() {
        let server = Server {
            refuses: true,
            ..Server::default()
        };
        let asked = calls(server, &[Wake::Held, Wake::Free, Wake::Held]);
        assert_eq!(asked, [inhibit(), inhibit()]);
    }
}
