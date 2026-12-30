//! The stations the person keeps, newest first, in `stations.yaml` in klang's data folder.
//! No address: a station plays only out of the list of the world's radios. What klang does
//! not know stays in the file: a higher `version`, fields, and entries it cannot read (a
//! newer klang's), which it does not show either.
//!
//! ```yaml
//! version: 1
//! stations:
//! - id: 9617a958-0601-11e8-ae97-52543be04c81
//!   name: Radio Eins
//!   place-id: town/DE/Berlin@52.52,13.41
//!   place: Berlin
//!   place-german: Berlin
//!   country: DE
//! ```

use std::path::PathBuf;
use std::sync::Mutex;

use klang_radiobrowser::{Place, Station};
use serde::{Deserialize, Serialize};
use serde_norway::{Mapping, Value};

use crate::keep;

const VERSION: u32 = 1;
pub(crate) const FILE: &str = "stations.yaml";

/// A station kept, with what names it while the list is not there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct KeptStation {
    pub id: String,
    pub name: String,
    pub place_id: String,
    /// The place's name, in English.
    pub place: String,
    /// Where it differs or is known to be the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_german: Option<String>,
    /// ISO 3166-1.
    #[serde(default)]
    pub country: String,
    /// Fields klang does not know.
    #[serde(flatten)]
    extra: Mapping,
}

impl KeptStation {
    fn of(station: &Station, place: &Place) -> KeptStation {
        KeptStation {
            id: station.id.clone(),
            name: station.name.clone(),
            place_id: place.id.clone(),
            place: place.name.clone(),
            place_german: place.german.clone(),
            country: place.country.clone(),
            extra: Mapping::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Entry {
    Station(KeptStation),
    /// One klang cannot read: written back as it is.
    Other(Value),
}

impl Entry {
    fn id(&self) -> Option<&str> {
        match self {
            Entry::Station(station) => Some(&station.id),
            Entry::Other(_) => None,
        }
    }
}

/// The file as a whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Document {
    #[serde(default = "version")]
    version: u32,
    #[serde(default)]
    stations: Vec<Entry>,
    #[serde(flatten)]
    extra: Mapping,
}

fn version() -> u32 {
    VERSION
}

impl Default for Document {
    fn default() -> Self {
        Document {
            version: VERSION,
            stations: Vec::new(),
            extra: Mapping::new(),
        }
    }
}

impl Document {
    fn kept(&self) -> Vec<KeptStation> {
        let station = |entry: &Entry| match entry {
            Entry::Station(station) => Some(station.clone()),
            Entry::Other(_) => None,
        };
        self.stations.iter().filter_map(station).collect()
    }

    /// `also`: the station's other ids, one of which it may be kept under.
    fn keep(&mut self, mut station: KeptStation, also: &[String]) {
        let id = station.id.clone();
        let same = |entry: &Entry| {
            entry
                .id()
                .is_some_and(|of| of == id || also.iter().any(|a| a == of))
        };
        let at = self.stations.iter().position(same);
        if let Some(Entry::Station(old)) = at.map(|at| &self.stations[at]) {
            station.extra = old.extra.clone();
        }
        self.stations.retain(|entry| !same(entry));
        self.stations
            .insert(at.unwrap_or(0), Entry::Station(station));
    }

    fn remove(&mut self, id: &str) -> bool {
        let before = self.stations.len();
        self.stations.retain(|entry| entry.id() != Some(id));
        self.stations.len() != before
    }
}

/// The list in memory and its file, read on first use: a library that is only built touches
/// no file.
pub(crate) struct Favourites {
    file: PathBuf,
    list: Mutex<Option<Document>>,
}

impl Favourites {
    pub(crate) fn open(file: PathBuf) -> Favourites {
        Favourites {
            file,
            list: Mutex::new(None),
        }
    }

    /// Newest first. A file that cannot be read is set aside, not written over.
    pub(crate) fn kept(&self) -> Vec<KeptStation> {
        let Ok(mut list) = self.list.lock() else {
            return Vec::new();
        };
        list.get_or_insert_with(|| keep::read_favourites(&self.file))
            .kept()
    }

    /// Keeps `station` first, or renews it where it is kept already, under one of its ids.
    pub(crate) fn keep(&self, station: &Station, place: &Place) {
        self.change(|list| {
            list.keep(KeptStation::of(station, place), &station.also);
            true
        });
    }

    pub(crate) fn forget(&self, id: &str) {
        self.change(|list| list.remove(id));
    }

    /// Writes the list when `edit` says it changed.
    fn change(&self, edit: impl FnOnce(&mut Document) -> bool) {
        let Ok(mut list) = self.list.lock() else {
            return;
        };
        let list = list.get_or_insert_with(|| keep::read_favourites(&self.file));
        if edit(list) {
            keep::write_favourites(&self.file, list);
        }
    }
}

#[cfg(test)]
mod tests;
