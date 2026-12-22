//! klang's symbol in the panel (StatusNotifierItem) with its menu. Knows D-Bus and nothing
//! of the player.
//!
//! ```text
//!   Core ── tell(Now) ──▶ thread "panel" ──▶ icon, tooltip, menu
//!   Core ◀── wishes() ─── clicks, menu   ◀── panel
//! ```
//!
//! Without a session bus or a panel klang runs as ever, only without its symbol.

use std::cell::Cell;
use std::sync::mpsc::{Receiver, Sender, channel};

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use ksni::{MenuItem, ToolTip, Tray};

use crate::mpris::{Now, Playing, Wish};

const NAME: &str = "klang";
/// Theme names; the panel colours them.
const ICON_PLAYING: &str = "media-playback-playing";
const ICON_PAUSED: &str = "media-playback-paused";
/// The variables that name the language of texts, the first one set counts.
const LOCALE_VARS: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// What the symbol shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shown {
    playing: Playing,
    /// "Title – Artist".
    song: Option<String>,
    can_play: bool,
    can_skip: bool,
}

impl Shown {
    fn of(now: &Now) -> Shown {
        let song = now.track.as_ref().map(|track| match track.artist.as_str() {
            "" => track.title.clone(),
            artist => format!("{} – {artist}", track.title),
        });
        Shown {
            playing: now.playing,
            song,
            can_play: now.can_play,
            can_skip: now.can_skip,
        }
    }
}

/// The core's end.
pub(crate) struct Panel {
    shows: Sender<Shown>,
    wishes: Receiver<Wish>,
    /// The last one told: the symbol hears of changes only.
    told: Shown,
}

impl Panel {
    /// Puts the symbol up in the background.
    pub(crate) fn open() -> Panel {
        let (shows, told) = channel();
        let (ask, wishes) = channel();
        let item = Item::new(Lang::of(|name| std::env::var(name).ok()), ask);
        let run = move || serve(item, &told);
        if let Err(why) = std::thread::Builder::new().name("panel".into()).spawn(run) {
            log::info!("no symbol in the panel: {why}");
        }
        Panel {
            shows,
            wishes,
            told: Shown::default(),
        }
    }

    /// On no bus: what the core tells comes out at the other end, and what is sent into the
    /// third reaches the core.
    #[cfg(all(test, feature = "demo"))]
    pub(crate) fn unplugged() -> (Panel, Receiver<Shown>, Sender<Wish>) {
        let (shows, told) = channel();
        let (ask, wishes) = channel();
        let panel = Panel {
            shows,
            wishes,
            told: Shown::default(),
        };
        (panel, told, ask)
    }

    pub(crate) fn tell(&mut self, now: &Now) {
        let shown = Shown::of(now);
        if shown == self.told {
            return;
        }
        self.told = shown.clone();
        // Fails only once the thread gave up, which it logged.
        let _ = self.shows.send(shown);
    }

    pub(crate) fn wishes(&self) -> Vec<Wish> {
        self.wishes.try_iter().collect()
    }
}

/// Keeps the symbol up to date until the core is gone.
fn serve(item: Item, told: &Receiver<Shown>) {
    // A panel that is not there yet, or restarts, is waited for.
    let handle = match item.assume_sni_available(true).spawn() {
        Ok(handle) => handle,
        Err(why) => return log::info!("no symbol in the panel: {why}"),
    };
    for shown in told {
        handle.update(|item| item.shown = shown);
    }
    handle.shutdown().wait();
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Lang {
    German,
    English,
}

impl Lang {
    /// As the window has it (`lang.js`): German for a locale of "de", else English.
    fn of(var: impl Fn(&str) -> Option<String>) -> Lang {
        let set = |name| var(name).filter(|value| !value.is_empty());
        match LOCALE_VARS.into_iter().find_map(set) {
            Some(locale) if locale.starts_with("de") => Lang::German,
            _ => Lang::English,
        }
    }

    fn t(self, german: &'static str, english: &'static str) -> &'static str {
        match self {
            Lang::German => german,
            Lang::English => english,
        }
    }
}

/// The item on the bus.
struct Item {
    shown: Shown,
    lang: Lang,
    ask: Sender<Wish>,
    /// A missing panel is logged once, not at each of its restarts.
    missed: Cell<bool>,
}

impl Item {
    fn new(lang: Lang, ask: Sender<Wish>) -> Item {
        Item {
            shown: Shown::default(),
            lang,
            ask,
            missed: Cell::new(false),
        }
    }

    fn wish(&self, wish: Wish) {
        let _ = self.ask.send(wish);
    }

    fn raise(&self) {
        // The panel sends the token just before the click; it is there only during the call.
        let token = ksni::current_xdg_activation_token();
        self.wish(Wish::Raise(klang_wire::usable_token(token)));
    }

    /// The first line of the menu; `_` would mark an accelerator, two show one.
    fn heading(&self) -> Option<MenuItem<Item>> {
        let song = self.shown.song.as_ref()?;
        let line = StandardItem {
            label: song.replace('_', "__"),
            enabled: false,
            ..StandardItem::default()
        };
        Some(line.into())
    }

    fn play_entry(&self) -> MenuItem<Item> {
        let can = self.shown.can_play;
        match self.shown.playing {
            Playing::Yes => entry(self.lang.t("Pause", "Pause"), can, |item| {
                item.wish(Wish::Pause);
            }),
            _ => entry(self.lang.t("Weiter", "Play"), can, |item| {
                item.wish(Wish::Play);
            }),
        }
    }
}

fn entry(label: &str, enabled: bool, act: fn(&Item)) -> MenuItem<Item> {
    StandardItem {
        label: label.to_string(),
        enabled,
        activate: Box::new(move |item: &mut Item| act(item)),
        ..StandardItem::default()
    }
    .into()
}

impl Tray for Item {
    fn id(&self) -> String {
        NAME.into()
    }

    fn title(&self) -> String {
        NAME.into()
    }

    fn icon_name(&self) -> String {
        match self.shown.playing {
            Playing::Yes => ICON_PLAYING,
            Playing::Paused | Playing::No => ICON_PAUSED,
        }
        .into()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.shown.song.clone().unwrap_or_else(|| NAME.into()),
            ..ToolTip::default()
        }
    }

    /// Left click.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.raise();
    }

    /// Middle click.
    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.wish(Wish::PlayPause);
    }

    fn menu(&self) -> Vec<MenuItem<Item>> {
        let lang = self.lang;
        let skip = self.shown.can_skip;
        let mut menu: Vec<MenuItem<Item>> = self.heading().into_iter().collect();
        menu.extend([
            entry(lang.t("Fenster öffnen", "Open window"), true, Item::raise),
            MenuItem::Separator,
            self.play_entry(),
            entry(lang.t("Nächster Song", "Next"), skip, |item| {
                item.wish(Wish::Next);
            }),
            entry(lang.t("Voriger Song", "Previous"), skip, |item| {
                item.wish(Wish::Back);
            }),
            MenuItem::Separator,
            entry(lang.t("Beenden", "Quit"), true, |item| {
                item.wish(Wish::Quit);
            }),
        ]);
        menu
    }

    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
        if !self.missed.replace(true) {
            log::info!("no panel for klang's symbol yet");
        }
        true
    }
}

#[cfg(test)]
mod tests;
