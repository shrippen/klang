//! Internet radio: the list, tuning by id, leaving it, and coming back to it in the next
//! klangd. Only ids go to and from the window; the address stays between player and server.

use klang_player::{AirState, InternetRadio, Library, Status};

use super::loads::Kind;
use super::{Brought, Core};

impl Core {
    pub(crate) fn load_radios(&mut self) -> i32 {
        self.spawn(Kind::Radios, |library| {
            let listed = library.internet_radios().map(Brought::radios);
            listed.map_err(|why| why.to_string())
        })
    }

    /// The list is asked for in the background; then the station plays. It counts as a
    /// station tuned to: only the last choice comes. The one on already goes on.
    pub(crate) fn tune_live(&mut self, id: &str) {
        self.book.chosen();
        if self.airing() == Some(id.to_string()) {
            return self.with_player(|player| player.resume());
        }
        let id = id.to_string();
        self.spawn(Kind::Tune, move |library| {
            find(&library, &id).map(Brought::tuned_live)
        });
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
        self.spawn(Kind::Tune, move |library| {
            let found = find(&library, &id).map(Brought::tuned_live);
            Ok(found.unwrap_or_else(|why| {
                log::info!("the internet radio does not come back: {why}");
                Brought::added()
            }))
        });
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

/// Music is heard: a song, or an internet radio that has not failed, and no pause.
pub(super) fn heard(status: &Status) -> bool {
    let air = status.on_air.as_ref();
    let on_air = air.is_some_and(|air| air.state != AirState::Failed);
    (status.song.is_some() || on_air) && !status.paused
}
