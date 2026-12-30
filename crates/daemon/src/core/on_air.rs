//! Internet radio: the list, tuning by id, leaving it, and coming back to it in the next
//! klangd. Only ids go to and from the window; the address stays between player and server.

use klang_player::{AirState, InternetRadio, Library, RadioAge, Status};

use super::loads::Kind;
use super::places::Refusal;
use super::{Brought, Core};

impl Core {
    pub(crate) fn load_radios(&mut self) -> i32 {
        self.spawn(Kind::Radios, |library| {
            let listed = library.internet_radios().map(Brought::radios);
            listed.map_err(|why| why.to_string())
        })
    }

    /// An error: the order was not written.
    pub(crate) fn order_radios(&self, ids: &[String]) -> Result<(), String> {
        match self.library() {
            Some(library) => library.order_radios(ids),
            None => Ok(()),
        }
    }

    /// The list is asked for in the background; then the station plays. It counts as a
    /// station tuned to: only the last choice comes. The one on already goes on.
    /// Returns the id its report carries, as `tune`.
    pub(crate) fn tune_live(&mut self, id: &str) -> i32 {
        self.book.chosen();
        if self.airing() == Some(id.to_string()) {
            self.with_player(|player| player.resume());
            return self.spawn(Kind::Tune, |_| Ok(Brought::on_air()));
        }
        let id = id.to_string();
        let load = self.spawn(Kind::Tune, move |library| {
            find(&library, &id).map(Brought::tuned_live)
        });
        self.book.wished(load);
        load
    }

    /// A station of the list of the world's radios, as `tune_live`; its address stays
    /// between player and service.
    pub(crate) fn tune_station(&mut self, id: &str) -> i32 {
        if !self.consented() {
            return self.refuse(Kind::Tune);
        }
        self.book.chosen();
        if self.airing() == Some(id.to_string()) {
            self.with_player(|player| player.resume());
            return self.spawn(Kind::Tune, |_| Ok(Brought::on_air()));
        }
        let (atlas, settings, id) = (self.atlas.clone(), self.settings.clone(), id.to_string());
        let load = self.spawn(Kind::Tune, move |library| {
            let found = atlas.station(&library, &settings, RadioAge::Current, &id);
            let tuned = found.map(|(station, place)| Brought::tuned_listed(station, place));
            tuned.or_else(Refusal::told)
        });
        self.book.listed(load);
        self.book.wished(load);
        load
    }

    pub(crate) fn leave_live(&mut self) {
        self.book.chosen();
        self.with_player(|player| player.leave_live());
    }

    /// The station of the klangd before, asked for once the server answers. Whatever goes
    /// wrong, nobody asked just now: silence, and a line in the log.
    pub(super) fn tune_in_again(&mut self) {
        let Some(id) = self.live_again.take() else {
            return;
        };
        let (atlas, settings) = (self.atlas.clone(), self.settings.clone());
        let load = self.spawn(Kind::Tune, move |library| {
            // The server's own, else one of the list.
            let found = find(&library, &id).map(Brought::live_back).or_else(|why| {
                let listed = atlas.station(&library, &settings, RadioAge::Any, &id);
                let back = listed.map(|(station, place)| Brought::listed_back(station, place));
                back.map_err(|list| list.after(&why))
            });
            Ok(found.unwrap_or_else(|why| {
                log::info!("the internet radio does not come back: {why}");
                Brought::added()
            }))
        });
        self.book.coming_back(load);
    }

    /// A pause asked while the station of load `id` was on its way holds it.
    pub(super) fn hold_back(&self, id: i32) {
        if self.book.holds(id) {
            self.with_player(|player| player.pause());
        }
    }

    fn airing(&self) -> Option<String> {
        let status = self.player.as_ref()?.status();
        status.on_air.map(|air| air.id)
    }
}

fn find(library: &Library, id: &str) -> Result<InternetRadio, String> {
    let radios = library.internet_radios().map_err(|why| why.to_string())?;
    let found = radios.into_iter().find(|radio| radio.id == id);
    found.ok_or_else(|| "no such internet radio".into())
}

/// What keeps a service without a window alive.
pub(super) fn sounds(status: &Status) -> bool {
    // One that is being asked for, maybe without end, is silence.
    let air = status.on_air.as_ref();
    let tries =
        air.is_some_and(|air| !matches!(air.state, AirState::Playing | AirState::Buffering));
    heard(status) && !tries
}

/// Music is heard: a song, or an internet radio that has not failed, and no pause.
pub(super) fn heard(status: &Status) -> bool {
    let air = status.on_air.as_ref();
    let on_air = air.is_some_and(|air| air.state != AirState::Failed);
    (status.song.is_some() || on_air) && !status.paused
}
