//! A desktop notification over the session bus (`org.freedesktop.Notifications`). Knows
//! D-Bus and nothing of the player.
//!
//! ```text
//!   Core ── show(Message) ──▶ thread "notify" ──▶ close the last song's, then Notify
//! ```
//!
//! Without a session bus or a notification server nothing is shown, quietly.

use std::collections::HashMap;
use std::path::PathBuf;

use zbus::{Connection, Proxy, Variant};

const APP_NAME: &str = "klang";
const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// How long the notice stays, in milliseconds.
const EXPIRE_MS: i32 = 5000;
/// What a server that reads markup in the body names among its capabilities.
const MARKUP: &str = "body-markup";

/// What a message is about: of the songs' notices only one stays, none in the history; one
/// about klang itself is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum About {
    Song,
    Klang,
}

/// What to show.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Message {
    pub(crate) about: About,
    pub(crate) title: String,
    pub(crate) body: String,
    /// A picture file; none: the server's default.
    pub(crate) cover: Option<PathBuf>,
}

/// Where the message goes: the bus, or in tests a channel.
pub(crate) struct Notifier {
    messages: async_channel::Sender<Message>,
}

impl Notifier {
    /// Goes on the bus in the background.
    pub(crate) fn open() -> Notifier {
        let (messages, told) = async_channel::unbounded();
        let run = move || {
            let served = async { serve(Connection::session().await?, told).await };
            if let Err(why) = zbus::block_on(served) {
                log::warn!("no notifications: {why}");
            }
        };
        if let Err(why) = std::thread::Builder::new().name("notify".into()).spawn(run) {
            log::warn!("no notifications: {why}");
        }
        Notifier { messages }
    }

    /// On no bus: what the core shows comes out at the other end. Only demo tests ask for it.
    #[cfg(all(test, feature = "demo"))]
    pub(crate) fn unplugged() -> (Notifier, async_channel::Receiver<Message>) {
        let (messages, told) = async_channel::unbounded();
        (Notifier { messages }, told)
    }

    pub(crate) fn show(&self, message: Message) {
        // Fails only once the thread gave up, which it logged.
        let _ = self.messages.try_send(message);
    }
}

/// The text of a message: "Title" over "Artist · Album" (what is not known is left out).
pub(crate) fn text(title: &str, artist: &str, album: &str) -> (String, String) {
    let parts: Vec<&str> = [artist, album]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    (title.to_string(), parts.join(" · "))
}

/// `body` for a server that reads markup: a name with `<b>` shows as it is.
fn escaped(body: &str) -> String {
    let body = body.replace('&', "&amp;");
    body.replace('<', "&lt;").replace('>', "&gt;")
}

async fn serve(bus: Connection, told: async_channel::Receiver<Message>) -> zbus::Result<()> {
    let server = Proxy::new(&bus, SERVICE, PATH, SERVICE).await?;
    // Asked before the first message, and again until the server answers.
    let mut markup = None;
    // The last song's notice, closed before the next: Plasma updates a replaced one that
    // has expired silently, with no popup and the old picture.
    let mut last_song = None;
    while let Ok(mut message) = told.recv().await {
        if markup.is_none() {
            markup = reads_markup(&server).await;
        }
        // Unknown counts as yes: `&amp;` is ugly, a foreign picture is worse.
        if markup.unwrap_or(true) {
            message.body = escaped(&message.body);
        }
        let about = message.about;
        if about == About::Song
            && let Some(id) = last_song.take()
        {
            close(&server, id).await;
        }
        match notify(&server, message).await {
            Ok(id) if about == About::Song => last_song = Some(id),
            Ok(_) => {}
            Err(why) => log::warn!("notification not shown: {why}"),
        }
    }
    Ok(())
}

async fn reads_markup(server: &Proxy<'_>) -> Option<bool> {
    let able: zbus::Result<Vec<String>> = server.call("GetCapabilities", &()).await;
    able.ok().map(|able| able.iter().any(|one| one == MARKUP))
}

async fn close(server: &Proxy<'_>, id: u32) {
    // An error is normal: the notice may be gone already.
    let closed: zbus::Result<()> = server.call("CloseNotification", &id).await;
    if let Err(why) = closed {
        log::debug!("notification {id} not closed: {why}");
    }
}

async fn notify(server: &Proxy<'_>, message: Message) -> zbus::Result<u32> {
    let icon = message
        .cover
        .map_or(String::new(), |path| path.to_string_lossy().into_owned());
    let actions: Vec<&str> = Vec::new();
    let mut hints: HashMap<&str, Variant<'_>> = HashMap::new();
    if message.about == About::Song {
        hints.insert("transient", Variant::from(true));
    }
    // Never replaces one: see `serve`.
    let replaces = 0u32;
    server
        .call(
            "Notify",
            &(
                APP_NAME,
                replaces,
                icon,
                message.title,
                message.body,
                actions,
                hints,
                EXPIRE_MS,
            ),
        )
        .await
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex};

    use zbus::connection::Builder;
    use zbus::{Guid, OwnedVariant, fdo, interface};

    use super::*;

    /// What the fake server was asked.
    #[derive(Debug, PartialEq)]
    enum Call {
        /// The id to replace, and whether the hint `transient` is set.
        Notify(u32, bool),
        Close(u32),
    }

    #[derive(Clone, Default)]
    struct Server {
        calls: Arc<Mutex<Vec<Call>>>,
        last: Arc<Mutex<u32>>,
        bodies: Arc<Mutex<Vec<String>>>,
        able: Vec<String>,
    }

    #[interface(name = "org.freedesktop.Notifications")]
    impl Server {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            _app: String,
            replaces: u32,
            _icon: String,
            _summary: String,
            body: String,
            _actions: Vec<String>,
            hints: HashMap<String, OwnedVariant>,
            _expire: i32,
        ) -> u32 {
            self.bodies.lock().unwrap().push(body);
            let transient = hints.get("transient") == Some(&OwnedVariant::from(true));
            let call = Call::Notify(replaces, transient);
            self.calls.lock().unwrap().push(call);
            let mut last = self.last.lock().unwrap();
            *last += 1;
            *last
        }

        fn get_capabilities(&self) -> Vec<String> {
            self.able.clone()
        }

        /// Fails, as for a notice that is gone already.
        fn close_notification(&self, id: u32) -> fdo::Result<()> {
            self.calls.lock().unwrap().push(Call::Close(id));
            Err(fdo::Error::Failed("no such notice".into()))
        }
    }

    /// What the server hears of these messages, over a pair of sockets instead of the bus.
    fn calls(messages: Vec<Message>) -> Vec<Call> {
        let server = Server::default();
        hear(&server, messages);
        std::mem::take(&mut server.calls.lock().unwrap())
    }

    fn hear(server: &Server, messages: Vec<Message>) {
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
        for message in messages {
            send.try_send(message).unwrap();
        }
        drop(send);
        zbus::block_on(serve(bus, told)).unwrap();
    }

    fn message(about: About, title: &str) -> Message {
        Message {
            about,
            title: title.into(),
            body: String::new(),
            cover: None,
        }
    }

    /// Plasma updates a notice it replaces silently once it expired: close, then a new one.
    #[test]
    fn the_next_song_closes_the_last_and_is_new() {
        let asked = calls(vec![message(About::Song, "a"), message(About::Song, "b")]);
        let wanted = [Call::Notify(0, true), Call::Close(1), Call::Notify(0, true)];
        assert_eq!(asked, wanted);
    }

    #[test]
    fn a_notice_about_klang_is_not_closed_by_a_song() {
        let messages = [(About::Song, "a"), (About::Klang, "k"), (About::Song, "b")];
        let asked = calls(messages.map(|(about, title)| message(about, title)).into());
        let wanted = [
            Call::Notify(0, true),
            Call::Notify(0, false),
            Call::Close(1),
            Call::Notify(0, true),
        ];
        assert_eq!(asked, wanted);
    }

    #[test]
    fn a_name_is_never_read_as_markup() {
        for (able, shown) in [
            (MARKUP, "&lt;b&gt;A &amp; B&lt;/b&gt;"),
            ("body", "<b>A & B</b>"),
        ] {
            let server = Server {
                able: vec![able.into()],
                ..Server::default()
            };
            let mut song = message(About::Song, "a");
            song.body = "<b>A & B</b>".into();
            hear(&server, vec![song]);
            assert_eq!(*server.bodies.lock().unwrap(), [shown]);
        }
    }

    #[test]
    fn the_text_is_title_over_artist_and_album() {
        let (title, body) = text("Ebbe", "Nomi", "Flut");
        assert_eq!((title.as_str(), body.as_str()), ("Ebbe", "Nomi · Flut"));
    }

    #[test]
    fn what_is_unknown_is_left_out() {
        assert_eq!(text("Ebbe", "", "Flut").1, "Flut");
        assert_eq!(text("Ebbe", "Nomi", "").1, "Nomi");
        assert_eq!(text("Ebbe", "", "").1, "");
    }
}
