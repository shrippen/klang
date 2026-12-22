//! A desktop notification over the session bus (`org.freedesktop.Notifications`). Knows
//! D-Bus and nothing of the player.
//!
//! ```text
//!   Core ── show(Message) ──▶ thread "notify" ──▶ Notify call, replacing the last one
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

/// What to show.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Message {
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
            if let Err(why) = zbus::block_on(serve(told)) {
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

async fn serve(told: async_channel::Receiver<Message>) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let server = Proxy::new(&bus, SERVICE, PATH, SERVICE).await?;
    // The id of the last notice: the next one takes its place, so only one stays.
    let mut last = 0u32;
    while let Ok(message) = told.recv().await {
        match notify(&server, last, message).await {
            Ok(id) => last = id,
            Err(why) => log::warn!("notification not shown: {why}"),
        }
    }
    Ok(())
}

async fn notify(server: &Proxy<'_>, replaces: u32, message: Message) -> zbus::Result<u32> {
    let icon = message
        .cover
        .map_or(String::new(), |path| path.to_string_lossy().into_owned());
    let actions: Vec<&str> = Vec::new();
    let hints: HashMap<&str, Variant<'_>> = HashMap::new();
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
    use super::*;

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
