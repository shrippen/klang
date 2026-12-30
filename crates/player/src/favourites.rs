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
//! `id` is the entry the person kept and stays it. Which station of a list an entry is, is
//! said by `Directory::first_of(entry.ids())`: the one of `id`, played through that entry;
//! only where the list no longer has `id`, the one of the first of `other-ids` it has. Entries
//! are never joined here. Each write brings those whose `id` the list has up to it: names, and
//! `other-ids` (at most `MOST_OTHER_IDS`) without what is another station's by now. An entry
//! whose `id` is missing is not rewritten. What klang cannot read stays.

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
}

/// Brings the fields of an entry up to `station`, the one of its own id. A field changes only
/// where what klang reads of it does, so what it does not know there stays.
fn follow(fields: &mut Mapping, station: &Station, list: &Directory) {
    let place = &list.places[station.place];
    follow_ids(fields, station, list);
    let german = place.german.as_deref();
    let texts = [
        (NAME, Some(station.name.as_str())),
        (PLACE_ID, Some(place.id.as_str())),
        (PLACE, Some(place.name.as_str())),
        (PLACE_GERMAN, german),
        (COUNTRY, Some(place.country.as_str())),
    ];
    for (key, now) in texts {
        let before = fields.get(key).and_then(Value::as_str);
        match now {
            Some(now) if before != Some(now) => {
                fields.insert(key.into(), now.into());
            }
            None if before.is_some() => {
                fields.shift_remove(key);
            }
            _ => {}
        }
    }
}

/// Takes out of `other-ids` what the list has at another station by now, and adds the other
/// ids of `station`. Ids the list does not know, and what is no id, stay.
fn follow_ids(fields: &mut Mapping, station: &Station, list: &Directory) {
    let own = fields.get(ID).and_then(Value::as_str);
    let before = match fields.get(OTHER_IDS) {
        None => Vec::new(),
        Some(Value::Sequence(others)) => others.clone(),
        // Not a list klang knows: left alone.
        Some(_) => return,
    };
    let here = |id: &str| list.first_of([id]).is_none_or(|of| of.id == station.id);
    let mut others = before.clone();
    others.retain(|of| of.as_str().is_none_or(here));
    for id in std::iter::once(&station.id).chain(&station.also) {
        let known = own == Some(id) || others.iter().any(|of| of.as_str() == Some(id));
        if !known && others.len() < MOST_OTHER_IDS {
            others.push(id.as_str().into());
        }
    }

    if others == before {
        return;
    }
    if others.is_empty() {
        fields.shift_remove(OTHER_IDS);
    } else {
        fields.insert(OTHER_IDS.into(), Value::Sequence(others));
    }
}

/// The id of the station of `list` that `kept` is.
fn station_of(list: &Directory, kept: &KeptStation) -> Option<String> {
    list.first_of(kept.ids()).map(|station| station.id)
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

    /// Keeps `station` first, unless an entry is it already.
    fn keep(&mut self, station: &Station, list: &Directory) {
        let is = |kept: &KeptStation| station_of(list, kept).as_deref() == Some(&station.id);
        let kept = self.kept().iter().any(is);
        let Some(entries) = self.entries() else {
            return;
        };
        if !kept {
            let mut fields = Mapping::new();
            fields.insert(ID.into(), station.id.as_str().into());
            follow(&mut fields, station, list);
            entries.insert(0, Value::Mapping(fields));
        }
        self.follow(list);
    }

    /// Drops the entry kept under `id`, and every one whose own id is of the same station of
    /// `list`. One that only another id leads there stays.
    fn remove(&mut self, id: &str, list: Option<&Directory>) {
        let own = self.kept().into_iter().find(|kept| kept.id == id);
        let gone = list.and_then(|list| match &own {
            Some(own) => station_of(list, own),
            None => list.first_of([id]).map(|station| station.id),
        });
        let dropped = |kept: KeptStation| {
            let same = || list.and_then(|list| list.first_of([kept.id.as_str()]));
            kept.id == id || (gone.is_some() && same().map(|station| station.id) == gone)
        };
        if let Some(entries) = self.entries() {
            entries.retain(|entry| !KeptStation::read(entry).is_some_and(dropped));
        }
        if let Some(list) = list {
            self.follow(list);
        }
    }

    /// Brings every entry whose own id `list` has up to it; the others are not rewritten.
    fn follow(&mut self, list: &Directory) {
        for entry in self.entries().into_iter().flatten() {
            let own = |kept: KeptStation| list.first_of([kept.id.as_str()]);
            let station = KeptStation::read(entry).and_then(own);
            if let (Some(station), Value::Mapping(fields)) = (station, entry) {
                follow(fields, &station, list);
            }
        }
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
