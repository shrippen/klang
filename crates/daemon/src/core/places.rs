//! The list of the world's internet radios (Radio Browser): its places, the stations of one,
//! and a station by id. Only with the person's yes; only ids and names go to the window.
//!
//! ```text
//!  load_places ──▶ read anew (renewed weekly by the player) ──▶ Atlas ◀── load_place, tune_station
//! ```
//! Every read runs on its load's own thread: it may take minutes the first time.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use klang_player::{Library, LibraryError, RadioAge, RadioDirectory, RadioStation, SettingsCell};

use super::brought::{Loaded, Then};
use super::loads::{Kind, Ticket};
use super::{Brought, Core};
use crate::lang::Lang;

/// Places and stations a search of the list brings at most, each.
const MOST_HITS: usize = 50;

/// Why the list gives nothing.
pub(super) enum Refusal {
    NoConsent,
    Why(String),
}

impl Refusal {
    /// As a load ends with it: without the yes there is no trouble to tell.
    pub(super) fn told(self) -> Loaded {
        match self {
            Refusal::NoConsent => Ok(Brought::refused()),
            Refusal::Why(why) => Err(why),
        }
    }

    /// Why a station of the klangd before stays away: neither the server, for `server`, nor
    /// the list had it. For the log: no address in it.
    pub(super) fn after(self, server: &str) -> String {
        let list = match self {
            Refusal::NoConsent => "Radio Browser is not allowed".into(),
            Refusal::Why(why) => why,
        };
        format!("server: {server}; list: {list}")
    }
}

impl From<LibraryError> for Refusal {
    fn from(why: LibraryError) -> Refusal {
        match why {
            LibraryError::RadioNotAllowed => Refusal::NoConsent,
            why => Refusal::Why(why.to_string()),
        }
    }
}

/// The list as last read, shared with the loads.
#[derive(Clone, Default)]
pub(super) struct Atlas(Arc<Mutex<Option<Arc<RadioDirectory>>>>);

impl Atlas {
    fn kept(&self) -> MutexGuard<'_, Option<Arc<RadioDirectory>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(all(test, feature = "demo"))]
    pub(super) fn holds(&self) -> bool {
        self.kept().is_some()
    }

    pub(super) fn forget(&self) {
        *self.kept() = None;
    }

    /// Read anew. The lock is not held meanwhile: the list at hand stays usable.
    fn renew(
        &self,
        library: &Library,
        settings: &SettingsCell,
        age: RadioAge,
    ) -> Result<Arc<RadioDirectory>, Refusal> {
        let read = library.radio_directory(settings, age)?;
        self.keep(Arc::new(read), settings)
    }

    fn keep(
        &self,
        read: Arc<RadioDirectory>,
        settings: &SettingsCell,
    ) -> Result<Arc<RadioDirectory>, Refusal> {
        let mut kept = self.kept();
        // Asked under the lock `forget` takes, after the setting is set: a no that came
        // meanwhile leaves nothing behind.
        if !settings.get().radio_browser {
            return Err(Refusal::NoConsent);
        }
        *kept = Some(read.clone());
        Ok(read)
    }

    /// The list at hand, else read now.
    fn get(
        &self,
        library: &Library,
        settings: &SettingsCell,
        age: RadioAge,
    ) -> Result<Arc<RadioDirectory>, Refusal> {
        let kept = self.kept().clone();
        match kept {
            Some(kept) => Ok(kept),
            None => self.renew(library, settings, age),
        }
    }

    /// Reads the list now unless one is at hand; without it nothing is lost but the look-up.
    pub(super) fn warm(&self, library: &Library, settings: &SettingsCell, age: RadioAge) {
        if let Err(Refusal::Why(why)) = self.get(library, settings, age) {
            log::info!("no radio list to look the kept stations up in: {why}");
        }
    }

    /// The station `id`, which may be one of its other ids, and the id of its place.
    pub(super) fn station(
        &self,
        library: &Library,
        settings: &SettingsCell,
        age: RadioAge,
        id: &str,
    ) -> Result<(RadioStation, String), Refusal> {
        let directory = self.get(library, settings, age)?;
        let is = |station: &&RadioStation| station.id == id || station.also.iter().any(|a| a == id);
        let found = directory.stations.iter().find(is);
        let station = found.ok_or_else(|| Refusal::Why("no such station".into()))?;
        let place = directory.places[station.place].id.clone();
        Ok((station.clone(), place))
    }
}

impl Core {
    pub(super) fn consented(&self) -> bool {
        self.settings.get().radio_browser
    }

    /// The list at hand, with the yes only.
    pub(super) fn listed_now(&self) -> Option<Arc<RadioDirectory>> {
        let list = self.atlas.kept().clone();
        list.filter(|_| self.consented())
    }

    /// A load of `kind` that ends at once for want of the yes, server or no server.
    pub(super) fn refuse(&mut self, kind: Kind) -> i32 {
        self.spawn_now(kind, || Ok(Brought::refused()))
    }

    /// What comes of the list, a failure too, counts only while the yes stands, and not
    /// for a load asked before it was taken back.
    pub(super) fn void(&self, ticket: Ticket, loaded: &Loaded) -> bool {
        // The station coming back is the list's only once it is found there.
        let found = matches!(
            loaded,
            Ok(Brought {
                then: Then::TuneListed(..) | Then::ListedBack(..),
                ..
            })
        );
        let of_list = found || self.book.asks_list(ticket);
        of_list && (!self.consented() || self.book.withdrawn(ticket))
    }

    /// The places into `places`.
    pub(crate) fn load_places(&mut self) -> i32 {
        if !self.consented() {
            return self.refuse(Kind::Places);
        }
        let (atlas, settings) = (self.atlas.clone(), self.settings.clone());
        let lang = Lang::from_env();
        self.spawn(Kind::Places, move |library| {
            let read = atlas.renew(&library, &settings, RadioAge::Current);
            let places = read.map(|directory| Brought::places(&directory, lang));
            places.or_else(Refusal::told)
        })
    }

    /// Places and stations that hold every word of `text` into `placeHits`.
    pub(crate) fn find_places(&mut self, text: &str) -> i32 {
        if !self.consented() {
            return self.refuse(Kind::FindPlaces);
        }
        let (atlas, settings, text) = (self.atlas.clone(), self.settings.clone(), text.to_string());
        self.spawn(Kind::FindPlaces, move |library| {
            let read = atlas.get(&library, &settings, RadioAge::Current);
            let hits = read.map(|directory| {
                let found = directory.search(&text, MOST_HITS);
                Brought::place_hits(&directory, &text, &found)
            });
            hits.or_else(Refusal::told)
        })
    }

    /// The stations of the place `id` into `place`.
    pub(crate) fn load_place(&mut self, id: &str) -> i32 {
        if !self.consented() {
            return self.refuse(Kind::Place);
        }
        let (atlas, settings, id) = (self.atlas.clone(), self.settings.clone(), id.to_string());
        self.spawn(Kind::Place, move |library| {
            let read = atlas.get(&library, &settings, RadioAge::Current);
            let directory = match read {
                Ok(directory) => directory,
                Err(refusal) => return refusal.told(),
            };
            let found = directory.places.iter().find(|place| place.id == id);
            let place = found.ok_or("no such place")?;
            Ok(Brought::place(&directory, place))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use klang_player::Settings;

    use super::*;
    use crate::core::Scratch;

    #[test]
    fn a_station_that_stays_away_says_both_reasons() {
        let server = "no such internet radio";
        let why = Refusal::Why("Radio Browser did not answer".into()).after(server);
        assert!(
            why.contains(server) && why.contains("did not answer"),
            "{why}"
        );
        let why = Refusal::NoConsent.after(server);
        assert!(why.contains(server) && why.contains("not allowed"), "{why}");
    }

    /// A read that ends after the yes was taken back leaves nothing behind.
    #[test]
    fn a_list_read_after_the_yes_is_gone_is_not_kept() {
        let atlas = Atlas::default();
        let kept = atlas.keep(Arc::default(), &SettingsCell::new(Settings::default()));

        assert!(matches!(kept, Err(Refusal::NoConsent)));
        assert!(atlas.kept().is_none());
    }

    /// The setting is set before the list is dropped: a load that ends between sees the no.
    #[test]
    fn the_no_is_set_before_the_list_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::scratch(dir.path(), Scratch::Servers);
        core.set_setting("radio-browser", "true").unwrap();
        let (atlas, settings) = (core.atlas.clone(), core.settings.clone());
        let (held, holds) = std::sync::mpsc::channel();

        // Holds the list, so `forget` waits, and looks at the setting then.
        let seen = std::thread::spawn(move || {
            let kept = atlas.kept();
            held.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            let yes = settings.get().radio_browser;
            drop(kept);
            yes
        });
        holds.recv().unwrap();
        core.set_setting("radio-browser", "false").unwrap();

        assert!(!seen.join().unwrap(), "dropped before the no was set");
    }
}
