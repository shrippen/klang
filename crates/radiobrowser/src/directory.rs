//! The stations in their places, and the search over them.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::fold::folded;
use crate::record::Record;

/// How a station's audio travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// https.
    Secure,
    /// http: others on the way can read and change it.
    Plain,
}

impl Wire {
    pub(crate) fn of(url: &str) -> Wire {
        if url.starts_with("https://") {
            Wire::Secure
        } else {
            Wire::Plain
        }
    }
}

/// How an entry plays that is not its station's `id`.
#[derive(Debug, Clone)]
pub(crate) struct Stream {
    url: String,
    codec: String,
    bitrate: u32,
}

impl Stream {
    pub(crate) fn of(record: &Record) -> Stream {
        Stream {
            url: record.url.clone(),
            codec: record.codec.clone(),
            bitrate: record.bitrate,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    /// Radio Browser's `stationuuid`.
    pub id: String,
    /// The ids of the other entries of the list that are this station. Which of them is
    /// `id` may change when the list is renewed.
    pub also: Vec<String>,
    pub name: String,
    pub url: String,
    pub wire: Wire,
    /// E.g. `MP3`, `AAC`; "" or `UNKNOWN` if not said.
    pub codec: String,
    /// kbit/s, 0 if not said.
    pub bitrate: u32,
    /// Genres and the like, separated by commas.
    pub tags: String,
    /// ISO 3166-1, "" if none.
    pub country: String,
    /// Times it was played lately, all its formats together.
    pub popularity: u32,
    /// Its place in `Directory::places`.
    pub place: usize,
}

/// What is known of where a place's stations are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A town: `name`, `lat` and `lon` are its own. It also holds the stations around it:
    /// within 15 km size and nearness count together (a much larger town wins over a nearer
    /// small one), farther out the nearest, up to 150 km.
    Town,
    /// Only the country: "somewhere in …".
    Country,
    /// Only a state of the USA.
    State,
    /// Only a region of another country: a German Land, a Spanish community.
    Region,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The same after every renewal of the list, and no two share one.
    pub id: String,
    pub kind: Kind,
    /// Of the town, country or state.
    pub name: String,
    /// The German name, where it differs or is known to be the same.
    pub german: Option<String>,
    /// ISO 3166-1.
    pub country: String,
    pub lat: f32,
    pub lon: f32,
    /// Places in `Directory::stations`, the busiest first.
    pub stations: Vec<usize>,
}

/// What a search found, the busiest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub places: Vec<usize>,
    pub stations: Vec<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Directory {
    /// The most stations first.
    pub places: Vec<Place>,
    pub stations: Vec<Station>,
    /// What each place and station is searched by, folded.
    pub(crate) place_words: Vec<String>,
    pub(crate) station_words: Vec<String>,
    /// The entries of `Station::also`.
    pub(crate) others: HashMap<String, Stream>,
    /// Id to place in `stations`.
    pub(crate) index: OnceLock<HashMap<String, usize>>,
}

fn holds(text: &str, words: &[&str]) -> bool {
    words.iter().all(|word| text.contains(word))
}

impl Directory {
    /// The station of the first of `ids` the list has, playing that entry: `url`, `wire`,
    /// `codec` and `bitrate` are the entry's, `id` stays the station's. With the ids a
    /// person knows a station by, their own first, this says which one it is now.
    pub fn first_of<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> Option<Station> {
        let index = self.index();
        let (id, at) = ids.into_iter().find_map(|id| Some((id, *index.get(id)?)))?;
        let mut station = self.stations[at].clone();
        if let Some(stream) = self.others.get(id).filter(|_| id != station.id) {
            station.url = stream.url.clone();
            station.wire = Wire::of(&stream.url);
            station.codec = stream.codec.clone();
            station.bitrate = stream.bitrate;
        }
        Some(station)
    }

    /// Where each id's station is, built once: a list has some 50 000.
    pub(crate) fn index(&self) -> &HashMap<String, usize> {
        self.index.get_or_init(|| {
            let ids = |(at, station): (usize, &Station)| {
                let all = std::iter::once(&station.id).chain(&station.also);
                all.map(|id| (id.clone(), at)).collect::<Vec<_>>()
            };
            self.stations.iter().enumerate().flat_map(ids).collect()
        })
    }

    /// Places by their town or country, stations by name, genre, town or country: every
    /// word of `text` must be there. At most `most` of each.
    pub fn search(&self, text: &str, most: usize) -> Found {
        let text = folded(text);
        // "köln, deutschland": a comma parts words as a space does.
        let parts = text.split(|c: char| c.is_whitespace() || c == ',');
        let words: Vec<&str> = parts.filter(|word| !word.is_empty()).collect();
        if words.is_empty() {
            return Found::default();
        }

        let places = (0..self.places.len())
            .filter(|&i| holds(&self.place_words[i], &words))
            .take(most)
            .collect();
        let mut stations: Vec<usize> = (0..self.stations.len())
            .filter(|&i| holds(&self.station_words[i], &words))
            .collect();
        stations.sort_by_key(|&i| std::cmp::Reverse(self.stations[i].popularity));
        stations.truncate(most);

        Found { places, stations }
    }
}
