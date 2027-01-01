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
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use ksni::{MenuItem, ToolTip, Tray};

use klang_wire::Show;

use crate::icons;
use crate::lang::Lang;
use crate::mpris::{Now, Playing, Wish};

const NAME: &str = "klang";
/// Theme names, for when klang's own icons are not there; the panel colours them.
const ICON_PLAYING: &str = "media-playback-playing";
const ICON_PAUSED: &str = "media-playback-paused";
/// Said while the camera is on: there may be no window that shows it.
const FILMS_DE: &str = "Die Kamera ist an, um deinem Kopf zu folgen.";
const FILMS_EN: &str = "The camera is on to follow your head.";

/// What the symbol shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shown {
    playing: Playing,
    /// "Title – Artist".
    song: Option<String>,
    can_play: bool,
    can_skip: bool,
    /// The camera is on.
    films: bool,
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
            films: now.films,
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
    /// Puts the symbol up in the background; `icons` is the folder of klang's own.
    pub(crate) fn open(icons: Option<PathBuf>) -> Panel {
        let (shows, told) = channel();
        let (ask, wishes) = channel();
        let item = Item::new(Lang::from_env(), ask, icons);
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

/// The item on the bus.
struct Item {
    shown: Shown,
    lang: Lang,
    ask: Sender<Wish>,
    icons: Option<PathBuf>,
    /// A missing panel is logged once, not at each of its restarts.
    missed: Cell<bool>,
}

impl Item {
    fn new(lang: Lang, ask: Sender<Wish>, icons: Option<PathBuf>) -> Item {
        Item {
            shown: Shown::default(),
            lang,
            ask,
            icons,
            missed: Cell::new(false),
        }
    }

    fn wish(&self, wish: Wish) {
        let _ = self.ask.send(wish);
    }

    fn raise(&self, show: Show) {
        // The panel sends the token just before the click; it is there only during the call.
        let token = ksni::current_xdg_activation_token();
        self.wish(Wish::Raise(klang_wire::usable_token(token), show));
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
        let (playing, paused) = match self.icons {
            Some(_) => (icons::PLAYING, icons::PAUSED),
            None => (ICON_PLAYING, ICON_PAUSED),
        };
        match self.shown.playing {
            Playing::Yes => playing,
            Playing::Paused | Playing::No => paused,
        }
        .into()
    }

    /// Empty: only the theme is asked.
    fn icon_theme_path(&self) -> String {
        let folder = self.icons.as_deref();
        folder.map_or_else(String::new, |folder| folder.to_string_lossy().into_owned())
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.shown.song.clone().unwrap_or_else(|| NAME.into()),
            description: match self.shown.films {
                true => self.lang.t(FILMS_DE, FILMS_EN).into(),
                false => String::new(),
            },
            ..ToolTip::default()
        }
    }

    /// Left click: the miniplayer beside it. A panel that does not say where sends 0, 0.
    fn activate(&mut self, x: i32, y: i32) {
        let at = (x, y) != (0, 0);
        self.raise(Show::Mini {
            at: at.then_some((x, y)),
        });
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
            entry(lang.t("Fenster öffnen", "Open window"), true, |item| {
                item.raise(Show::Window);
            }),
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
