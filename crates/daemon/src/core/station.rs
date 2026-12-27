//! The stations: which there are, and tuning to one.

use klang_player::{Station, today};

use super::loads::Kind;
use super::{Brought, Core};

impl Core {
    pub(crate) fn load_stations(&mut self) -> i32 {
        self.spawn(Kind::Stations, |library| {
            let listed = library.stations(today()).map(Brought::stations);
            listed.map_err(|why| why.to_string())
        })
    }

    /// The station's songs load in the background; then it plays. The one on already goes on
    /// (also out of a pause), and another still loading does not come.
    pub(crate) fn tune(&mut self, id: &str) -> i32 {
        self.book.chosen();
        let station = Station::parse(id);
        if station.is_some() && self.station() == station {
            self.with_player(|player| player.resume());
            return self.spawn(Kind::Tune, |_| Ok(Brought::on_air()));
        }
        self.spawn(Kind::Tune, move |library| {
            let station = station.ok_or("no such station")?;
            let pool = library.station_pool(station, today());
            let tuned = pool.map(|pool| Brought::tuned((station, pool)));
            tuned.map_err(|why| why.to_string())
        })
    }

    fn station(&self) -> Option<Station> {
        self.player
            .as_ref()
            .and_then(|player| player.status().station)
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests;
