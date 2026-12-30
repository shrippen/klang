//! The stations the person keeps, newest first, in `stations.yaml` in klang's data folder.
//! No address: a station plays only out of the list of the world's radios. The file is held
//! as the YAML it is and read before every use, so what klang does not know stays (any
//! `version`, fields, tags, entries it cannot read), and so does a change from outside.
//!
//! ```yaml
//! version: 1
//! stations:
//! - id: 9617a958-0601-11e8-ae97-52543be04c81
//!   other-ids: [960c8b95-0601-11e8-ae97-52543be04c81]   # left out when there are none
//!   name: Radio Eins
//!   place-id: town/DE/Berlin@52.52,13.41
//!   place: Berlin
//!   place-german: Berlin
//!   country: DE
//! ```
//!
//! `id` is the entry the person kept and stays it; it is the one played while the list has it.
//! A station is found by any of its ids. Each write brings the entries up to the list at
//! hand: its names and every id seen (at most `MOST_OTHER_IDS` beside `id`), so it is still
//! found when Radio Browser drops that entry.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use klang_radiobrowser::{Directory, Station};
use serde::{Deserialize, Serialize};
use serde_norway::{Mapping, Value};

use crate::keep;

const VERSION: u32 = 1;
pub(crate) const FILE: &str = "stations.yaml";
/// One station is rarely entered more than a handful of times.
const MOST_OTHER_IDS: usize = 16;

/// The keys klang knows, of the file and of a station.
const VERSION_KEY: &str = "version";
const STATIONS: &str = "stations";
const ID: &str = "id";
const OTHER_IDS: &str = "other-ids";
const NAME: &str = "name";
const PLACE_ID: &str = "place-id";
const PLACE: &str = "place";
const PLACE_GERMAN: &str = "place-german";
const COUNTRY: &str = "country";

/// A station kept, with what names it while the list is not there.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptStation {
    pub id: String,
    pub name: String,
    pub place_id: String,
    /// The place's name, in English.
    pub place: String,
    /// Where it differs or is known to be the same.
    pub place_german: Option<String>,
    /// ISO 3166-1.
    pub country: String,
    other_ids: Vec<String>,
}

impl KeptStation {
    /// Every id it was seen under, `id` first.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.id)
            .chain(&self.other_ids)
            .map(String::as_str)
    }

    /// None: not a station klang can read.
    fn read(entry: &Value) -> Option<KeptStation> {
        let Value::Mapping(fields) = entry else {
            return None;
        };
        let text = |key: &str| fields.get(key).and_then(Value::as_str).map(str::to_string);
        let others = fields.get(OTHER_IDS).and_then(Value::as_sequence);
        let others = others.into_iter().flatten().filter_map(Value::as_str);
        Some(KeptStation {
            id: text(ID)?,
            name: text(NAME)?,
            place_id: text(PLACE_ID)?,
            place: text(PLACE)?,
            place_german: text(PLACE_GERMAN),
            country: text(COUNTRY).unwrap_or_default(),
            other_ids: others.map(str::to_string).collect(),
        })
    }

    /// Into the fields of its entry; those klang does not know stay.
    fn write(&self, fields: &mut Mapping) {
        let mut put = |key: &str, value: Option<Value>| match value {
            Some(value) => {
                fields.insert(key.into(), value);
            }
            None => {
                fields.shift_remove(key);
            }
        };
        let others = self.other_ids.iter().map(|id| Value::from(id.as_str()));
        let others = (!self.other_ids.is_empty()).then(|| Value::Sequence(others.collect()));
        put(ID, Some(self.id.as_str().into()));
        put(OTHER_IDS, others);
        put(NAME, Some(self.name.as_str().into()));
        put(PLACE_ID, Some(self.place_id.as_str().into()));
        put(PLACE, Some(self.place.as_str().into()));
        put(PLACE_GERMAN, self.place_german.as_deref().map(Value::from));
        put(COUNTRY, Some(self.country.as_str().into()));
    }

    fn holds(&self, ids: &[String]) -> bool {
        self.ids().any(|id| ids.iter().any(|of| of == id))
    }

    /// As the list has `station` now. `id` stays the entry the person kept, which is the one
    /// played; the station's other ids are added to those seen.
    fn renew(&mut self, station: &Station, list: &Directory) {
        let place = &list.places[station.place];
        self.add(std::iter::once(&station.id).chain(&station.also));
        self.name = station.name.clone();
        self.place_id = place.id.clone();
        self.place = place.name.clone();
        self.place_german = place.german.clone();
        self.country = place.country.clone();
    }

    fn add<'a>(&mut self, ids: impl Iterator<Item = &'a String>) {
        for id in ids {
            let known = self.ids().any(|of| of == id);
            if !known && self.other_ids.len() < MOST_OTHER_IDS {
                self.other_ids.push(id.clone());
            }
        }
    }
}

/// The station of `list` that has one of `ids`, the first of them that any has.
fn listed<'a>(list: &'a Directory, ids: &[String]) -> Option<&'a Station> {
    let has = |id: &String| {
        list.stations
            .iter()
            .find(|station| station.id == *id || station.also.contains(id))
    };
    ids.iter().find_map(has)
}

/// The file as a whole, as it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Value", into = "Value")]
pub(crate) struct Document(Mapping);

impl Default for Document {
    fn default() -> Self {
        let mut file = Mapping::new();
        file.insert(VERSION_KEY.into(), VERSION.into());
        file.insert(STATIONS.into(), Value::Sequence(Vec::new()));
        Document(file)
    }
}

impl From<Document> for Value {
    fn from(file: Document) -> Value {
        Value::Mapping(file.0)
    }
}

impl TryFrom<Value> for Document {
    type Error = &'static str;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        let mut file = match value {
            Value::Null => return Ok(Document::default()),
            Value::Mapping(file) => file,
            _ => return Err("not a mapping"),
        };
        if !file.contains_key(VERSION_KEY) {
            let mut with = Document::default().0;
            with.extend(file);
            return Document::try_from(Value::Mapping(with));
        }
        match file.get(STATIONS) {
            Some(Value::Sequence(_)) => {}
            None | Some(Value::Null) => {
                file.insert(STATIONS.into(), Value::Sequence(Vec::new()));
            }
            Some(_) => return Err("stations is not a list"),
        }
        Ok(Document(file))
    }
}

impl Document {
    fn entries(&mut self) -> Option<&mut Vec<Value>> {
        self.0.get_mut(STATIONS).and_then(Value::as_sequence_mut)
    }

    fn kept(&self) -> Vec<KeptStation> {
        let entries = self.0.get(STATIONS).and_then(Value::as_sequence);
        let entries = entries.into_iter().flatten();
        entries.filter_map(KeptStation::read).collect()
    }

    /// Keeps `station` first, or renews it where it is kept already.
    fn keep(&mut self, station: &Station, list: &Directory) {
        let mut ids = vec![station.id.clone()];
        ids.extend(station.also.iter().cloned());
        let kept = self.kept().iter().any(|kept| kept.holds(&ids));
        let Some(entries) = self.entries() else {
            return;
        };
        if !kept {
            let mut new = KeptStation {
                id: station.id.clone(),
                name: String::new(),
                place_id: String::new(),
                place: String::new(),
                place_german: None,
                country: String::new(),
                other_ids: Vec::new(),
            };
            new.renew(station, list);
            let mut fields = Mapping::new();
            new.write(&mut fields);
            entries.insert(0, Value::Mapping(fields));
        }
        self.renew(list);
    }

    /// Drops every entry that is the station `id`.
    fn remove(&mut self, id: &str, list: Option<&Directory>) {
        let mut ids = vec![id.to_string()];
        for kept in self.kept() {
            if kept.ids().any(|of| of == id) {
                ids.extend(kept.ids().map(str::to_string));
            }
        }
        if let Some(station) = list.and_then(|list| listed(list, &ids)) {
            ids.push(station.id.clone());
            ids.extend(station.also.iter().cloned());
        }
        if let Some(entries) = self.entries() {
            entries.retain(|entry| !KeptStation::read(entry).is_some_and(|kept| kept.holds(&ids)));
        }
        if let Some(list) = list {
            self.renew(list);
        }
    }

    /// Brings the entries up to `list`; two that are one station there become the first.
    fn renew(&mut self, list: &Directory) {
        let Some(entries) = self.entries() else {
            return;
        };
        let mut seen: Vec<(String, usize)> = Vec::new();
        let mut renewed: Vec<Value> = Vec::new();
        for mut entry in std::mem::take(entries) {
            let Some(mut kept) = KeptStation::read(&entry) else {
                renewed.push(entry);
                continue;
            };
            let ids: Vec<String> = kept.ids().map(str::to_string).collect();
            let Some(station) = listed(list, &ids) else {
                renewed.push(entry);
                continue;
            };
            kept.renew(station, list);
            let first = seen.iter().find(|(id, _)| *id == station.id);
            if let Some(&(_, at)) = first {
                if let (Some(mut first), Value::Mapping(fields)) =
                    (KeptStation::read(&renewed[at]), &mut renewed[at])
                {
                    first.add(ids.iter());
                    first.write(fields);
                }
                continue;
            }
            if let Value::Mapping(fields) = &mut entry {
                kept.write(fields);
            }
            seen.push((station.id.clone(), renewed.len()));
            renewed.push(entry);
        }
        *entries = renewed;
    }
}

/// The file; a library that is only built touches none.
pub(crate) struct Favourites {
    file: PathBuf,
    /// One change at a time.
    turn: Mutex<()>,
}

impl Favourites {
    pub(crate) fn open(file: PathBuf) -> Favourites {
        Favourites {
            file,
            turn: Mutex::new(()),
        }
    }

    /// Newest first. A file that cannot be read is set aside, not written over.
    pub(crate) fn kept(&self) -> Vec<KeptStation> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        keep::read_favourites(&self.file).kept()
    }

    pub(crate) fn keep(&self, station: &Station, list: &Directory) -> Result<(), String> {
        self.change(|file| file.keep(station, list))
    }

    pub(crate) fn forget(&self, id: &str, list: Option<&Directory>) -> Result<(), String> {
        self.change(|file| file.remove(id, list))
    }

    /// Reads, edits, and writes the file when that changed something.
    fn change(&self, edit: impl FnOnce(&mut Document)) -> Result<(), String> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file = keep::read_favourites(&self.file);
        let before = file.clone();
        edit(&mut file);
        if file == before {
            return Ok(());
        }
        keep::write_favourites(&self.file, &file)
    }
}

#[cfg(test)]
mod tests;
