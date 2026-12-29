//! From the list to places.
//!
//! ```text
//!  Record ─▶ playable? ─▶ where: a spot, or only a region ─▶ the same station once (`merge.rs`)
//!                           (no coordinates, or a point a      └▶ only a region? name, state (`locate.rs`)
//!                            geocoder gives for a whole land)      └▶ spots near each other: one town
//!                                                                     └▶ Place + Station
//! ```

use std::collections::HashMap;

use crate::directory::{Directory, Kind, Place, Station, Wire};
use crate::fold::searched;
use crate::gazetteer::{Gazetteer, Town, cells_near, distance};
use crate::locate;
use crate::merge::{Merged, merged};
use crate::record::{Record, on_globe};

/// Stations on one spot, without a state said, that make it suspect of being a country's
/// middle.
const COUNTRY_CROWD: usize = 3;
/// Share of them that say no state: a geocoder given only the country has none.
const NO_STATE: f32 = 0.95;
/// No town this large within so many kilometres: else the spot means that town.
const MIDDLE_TOWN: u32 = 100;
const MIDDLE_TOWN_KM: f32 = 5.0;
/// How far from a country's middle, as a share of its width, a geocoder's may lie.
const MIDDLE_SHARE: f32 = 0.6;
/// The same for a state of the USA: many stations say that state, no town there.
const STATE_CROWD: usize = 10;
const STATE_TOWN: u32 = 50;
const STATE_TOWN_KM: f32 = 6.0;
const STATE_MIDDLE_KM: f32 = 400.0;
const USA: &str = "US";
/// Washington the state is often entered as Washington the city.
const WASHINGTON: &str = "Washington";
const CAPITAL: (f32, f32) = (38.907, -77.037);
const CAPITAL_KM: f32 = 5.0;
/// Spots closer than this are one town.
const ONE_TOWN_KM: f32 = 12.0;
/// A town this close may give a spot its name; large ones win over nearer small ones.
const NAME_KM: f32 = 15.0;
const NAME_HALF_KM: f32 = 4.0;
/// Two places of one name this close are one.
const SAME_NAME_KM: f32 = 40.0;
/// Coordinates farther than this from any town say nothing: only the country holds.
const NEAR_KM: f32 = 150.0;
/// What people also call a country.
const COUNTRY_ALSO: [(&str, &str); 3] = [("US", "usa"), ("GB", "uk"), ("AE", "uae")];
/// Where a record's station is: a point, or only a land or state.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Spot {
    /// Latitude and longitude in thousandths of a degree.
    Point(i32, i32),
    Country,
    State(String),
    /// The code of a region, e.g. `DE.02`.
    Area(String),
}

fn thousandths(value: f32) -> i32 {
    (value * 1000.0).round() as i32
}

fn degrees(at: (i32, i32)) -> (f32, f32) {
    (at.0 as f32 / 1000.0, at.1 as f32 / 1000.0)
}

/// Whether klang can play it: a public web address, no HLS, no video.
fn playable(record: &Record) -> bool {
    let url = record.url.to_ascii_lowercase();
    let path = url.split(['?', '#']).next().unwrap_or_default();

    klang_http::is_public(&record.url)
        && !record.hls
        && !path.ends_with(".m3u8")
        && !record.codec.contains(',')
}

/// On the globe, and not (0, 0): that is what forms fill in by themselves.
fn real(&(lat, lon): &(f32, f32)) -> bool {
    on_globe(lat, lon) && (lat.abs() > 0.01 || lon.abs() > 0.01)
}

/// The spot a record names by itself.
fn entered(record: &Record, gazetteer: &Gazetteer) -> Spot {
    let state = record.country == USA && gazetteer.states.contains_key(&record.state);
    let Some(at) = record.at.filter(real) else {
        return match state {
            true => Spot::State(record.state.clone()),
            false => Spot::Country,
        };
    };
    if state && record.state == WASHINGTON && distance(at, CAPITAL) <= CAPITAL_KM {
        return Spot::State(record.state.clone());
    }

    Spot::Point(thousandths(at.0), thousandths(at.1))
}

fn large_town(gazetteer: &Gazetteer, at: (f32, f32), thousands: u32, km: f32) -> bool {
    gazetteer
        .within(at, km)
        .any(|(town, _)| town.thousands >= thousands)
}

/// What the many stations on one point of `country` say it means instead.
fn crowd_means(
    gazetteer: &Gazetteer,
    country: &str,
    at: (f32, f32),
    crowd: &[&Record],
) -> Option<Spot> {
    let stateless = crowd.iter().filter(|r| r.state.is_empty()).count();
    if crowd.len() >= COUNTRY_CROWD
        && stateless as f32 >= NO_STATE * crowd.len() as f32
        && !large_town(gazetteer, at, MIDDLE_TOWN, MIDDLE_TOWN_KM)
        && gazetteer.countries.get(country).is_some_and(|land| {
            let near = |&middle| distance(at, middle) <= MIDDLE_SHARE * land.size;
            land.middles.iter().any(near)
        })
    {
        return Some(Spot::Country);
    }

    if country != USA || crowd.len() < STATE_CROWD {
        return None;
    }
    let name = &crowd[0].state;
    let state = gazetteer.states.get(name)?;
    let all = crowd.iter().all(|r| &r.state == name);
    let middle = all
        && distance(at, state.at) <= STATE_MIDDLE_KM
        && !large_town(gazetteer, at, STATE_TOWN, STATE_TOWN_KM);

    middle.then(|| Spot::State(name.clone()))
}

/// Every record with its country and spot.
fn spotted<'a>(records: &'a [Record], gazetteer: &Gazetteer) -> Vec<(&'a Record, Spot)> {
    let kept = records
        .iter()
        .filter(|r| playable(r) && (!r.country.is_empty() || r.at.as_ref().is_some_and(real)));
    let mut spotted: Vec<_> = kept.map(|r| (r, entered(r, gazetteer))).collect();

    let mut crowds: HashMap<(&str, Spot), Vec<&Record>> = HashMap::new();
    for (record, spot) in &spotted {
        if matches!(spot, Spot::Point(..)) {
            let crowd = crowds.entry((&record.country, spot.clone())).or_default();
            crowd.push(record);
        }
    }
    let meant: HashMap<(&str, Spot), Spot> = crowds
        .into_iter()
        .filter_map(|((country, spot), crowd)| {
            let Spot::Point(lat, lon) = spot else {
                return None;
            };
            let means = crowd_means(gazetteer, country, degrees((lat, lon)), &crowd)?;
            Some(((country, spot), means))
        })
        .collect();
    for (record, spot) in &mut spotted {
        if let Some(means) = meant.get(&(record.country.as_str(), spot.clone())) {
            *spot = means.clone();
        }
    }

    spotted
}

/// E.g. `state/US/Texas`.
fn named_id(kind: Kind, country: &str, name: &str) -> String {
    let kind = match kind {
        Kind::Town => "town",
        Kind::Near => "near",
        Kind::Country => "country",
        Kind::State => "state",
        Kind::Region => "region",
    };

    format!("{kind}/{country}/{name}")
}

/// A place of one point or more, before its stations are known, and where it is to lie in
/// the end: one near a town lies at that town, whichever of its points is the busiest.
fn town(gazetteer: &Gazetteer, at: (f32, f32), country: &str) -> Option<(Place, (f32, f32))> {
    let weight = |(town, far): &(&Town, f32)| {
        town.thousands.max(1) as f32 / (1.0 + far / NAME_HALF_KM).powi(2)
    };
    let own = gazetteer
        .within(at, NAME_KM)
        .filter(|(town, _)| country.is_empty() || town.country == country);
    let near = own.max_by(|a, b| weight(a).total_cmp(&weight(b)));
    let (town, kind) = match near {
        Some((town, _)) => (town, Kind::Town),
        None => (gazetteer.nearest(at, country, NEAR_KM)?, Kind::Near),
    };

    // Fixed to the town that names it, so the list's ups and downs change no id.
    let fixed = format!("{:.2},{:.2}", town.at.0, town.at.1);
    let land = match country {
        "" => town.country.as_str(),
        country => country,
    };

    let lies = match kind {
        Kind::Near => town.at,
        _ => at,
    };
    let place = Place {
        id: format!("{}@{fixed}", named_id(kind, land, &town.name)),
        kind,
        name: town.name.clone(),
        german: town.german.clone(),
        country: land.to_string(),
        lat: at.0,
        lon: at.1,
        stations: Vec::new(),
    };

    Some((place, lies))
}

fn region(gazetteer: &Gazetteer, country: &str, spot: &Spot) -> Option<Place> {
    let (kind, name, german, at) = match spot {
        Spot::Area(code) => {
            let area = gazetteer.areas.get(code)?;
            (
                Kind::Region,
                area.name.clone(),
                area.german.clone(),
                area.at,
            )
        }
        Spot::State(name) => {
            let state = gazetteer.states.get(name)?;
            (Kind::State, name.clone(), state.german.clone(), state.at)
        }
        _ => match gazetteer.countries.get(country) {
            Some(land) => (
                Kind::Country,
                land.name.clone(),
                land.german.clone(),
                land.at,
            ),
            // A land the map does not name: its largest town stands for it.
            None => {
                let towns = gazetteer.towns.iter().filter(|t| t.country == country);
                let largest = towns.max_by_key(|town| town.thousands)?;
                (
                    Kind::Country,
                    country.to_string(),
                    country.to_string(),
                    largest.at,
                )
            }
        },
    };

    Some(Place {
        id: named_id(kind, country, &name),
        kind,
        name,
        german: Some(german),
        country: country.to_string(),
        lat: at.0,
        lon: at.1,
        stations: Vec::new(),
    })
}

/// The places of the points in use: points near a busier one join it, and two of one name
/// close together are one. Gives each point the number of its place.
fn towns(
    gazetteer: &Gazetteer,
    stations: &[Merged],
    places: &mut Vec<Place>,
) -> HashMap<(i32, i32), usize> {
    let mut crowd: HashMap<(i32, i32), (usize, &str)> = HashMap::new();
    for station in stations {
        if let Spot::Point(lat, lon) = station.spot {
            let entry = crowd
                .entry((lat, lon))
                .or_insert((0, station.best.country.as_str()));
            entry.0 += 1;
        }
    }
    let mut points: Vec<_> = crowd.into_iter().collect();
    points.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));

    let mut given: HashMap<(i32, i32), usize> = HashMap::new();
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut names: HashMap<(String, String), Vec<usize>> = HashMap::new();
    // Moved once all points are joined, which goes by where the points are.
    let mut moved = Vec::new();
    for (point, (_, country)) in points {
        let at = degrees(point);
        let close = |km: f32, i: &usize| distance(at, (places[*i].lat, places[*i].lon)) <= km;
        let joins = cells_near(at, ONE_TOWN_KM)
            .filter_map(|cell| cells.get(&cell))
            .flatten()
            .find(|i| close(ONE_TOWN_KM, i))
            .copied();
        if let Some(place) = joins {
            given.insert(point, place);
            continue;
        }

        let Some((new, lies)) = town(gazetteer, at, country) else {
            continue;
        };
        let twins = names
            .entry((new.name.clone(), new.country.clone()))
            .or_default();
        // Far apart and near the same town is one place too: they would share an id.
        let twin = |i: &&usize| places[**i].id == new.id || close(SAME_NAME_KM, i);
        if let Some(&twin) = twins.iter().find(twin) {
            given.insert(point, twin);
            continue;
        }
        twins.push(places.len());
        let cell = (at.0.floor() as i32, at.1.floor() as i32);
        cells.entry(cell).or_default().push(places.len());
        given.insert(point, places.len());
        moved.push((places.len(), lies));
        places.push(new);
    }
    for (place, lies) in moved {
        (places[place].lat, places[place].lon) = lies;
    }

    given
}

/// Where a station is that only has a land or state: its name, then its state field. Where
/// the two disagree, neither names a town.
fn told(gazetteer: &Gazetteer, station: &Merged) -> Option<Spot> {
    if !matches!(station.spot, Spot::Country | Spot::State(_)) {
        return None;
    }
    let (country, state) = (&station.best.country, &station.best.state);
    let town = match locate::by_name(gazetteer, station.name, country) {
        Some(town) if locate::disputed(gazetteer, town, country, state) => None,
        named => named.or_else(|| locate::by_state(gazetteer, country, state)),
    };
    if let Some(town) = town {
        return Some(Spot::Point(thousandths(town.at.0), thousandths(town.at.1)));
    }
    if station.spot != Spot::Country {
        return None;
    }
    let area = locate::area(gazetteer, country, state)?;

    Some(Spot::Area(area.to_string()))
}

/// Stations into their places; the busiest places and, in each, the busiest stations first.
fn placed(gazetteer: &Gazetteer, mut stations: Vec<Merged>) -> (Vec<Place>, Vec<Station>) {
    for station in &mut stations {
        if let Some(spot) = told(gazetteer, station) {
            station.spot = spot;
        }
    }
    let mut places = Vec::new();
    let points = towns(gazetteer, &stations, &mut places);
    let mut regions: HashMap<(&str, Spot), usize> = HashMap::new();

    let mut out: Vec<Station> = Vec::new();
    for station in stations {
        let country = station.best.country.as_str();
        let point = match &station.spot {
            Spot::Point(lat, lon) => points.get(&(*lat, *lon)).copied(),
            _ => None,
        };
        // A point no town is near holds only the country.
        let spot = match &station.spot {
            Spot::Point(..) => Spot::Country,
            spot => spot.clone(),
        };
        let place = point.or_else(|| {
            if country.is_empty() {
                return None;
            }
            regions.get(&(country, spot.clone())).copied().or_else(|| {
                let new = region(gazetteer, country, &spot)?;
                places.push(new);
                regions.insert((country, spot), places.len() - 1);
                Some(places.len() - 1)
            })
        });
        let Some(place) = place else {
            continue;
        };
        places[place].stations.push(out.len());
        let secure = station.best.url.starts_with("https://");
        out.push(Station {
            id: station.best.id.clone(),
            name: station.name.to_string(),
            url: station.best.url.clone(),
            wire: if secure { Wire::Secure } else { Wire::Plain },
            codec: station.best.codec.clone(),
            bitrate: station.best.bitrate,
            tags: station.best.tags.clone(),
            country: country.to_string(),
            popularity: station.clicks,
            place,
        });
    }

    for place in &mut places {
        place
            .stations
            .sort_by_key(|&i| (std::cmp::Reverse(out[i].popularity), i));
    }
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(places[i].stations.len()), i));
    let mut to = vec![0; places.len()];
    for (new, &old) in order.iter().enumerate() {
        to[old] = new;
    }
    for station in &mut out {
        station.place = to[station.place];
    }
    let places = order
        .into_iter()
        .map(|old| std::mem::replace(&mut places[old], Place::empty()))
        .collect();

    (places, out)
}

impl Place {
    fn empty() -> Place {
        Place {
            id: String::new(),
            kind: Kind::Town,
            name: String::new(),
            german: None,
            country: String::new(),
            lat: 0.0,
            lon: 0.0,
            stations: Vec::new(),
        }
    }
}

/// Every name of the country `code`.
fn country_words(gazetteer: &Gazetteer, code: &str) -> String {
    let names = gazetteer.countries.get(code);
    let mut words = names.map_or(String::new(), |c| format!("{} {}", c.name, c.german));
    for (_, also) in COUNTRY_ALSO.iter().filter(|(of, _)| *of == code) {
        words.push(' ');
        words.push_str(also);
    }

    words
}

fn place_words(gazetteer: &Gazetteer, place: &Place) -> String {
    let german = place.german.as_deref().unwrap_or_default();
    let country = country_words(gazetteer, &place.country);

    searched(&format!("{} {german} {country}", place.name))
}

impl Directory {
    /// Puts the records into places. Takes a moment for a whole list: call it once.
    pub fn arrange(records: Vec<Record>) -> Directory {
        let gazetteer = Gazetteer::shipped();
        let stations = merged(spotted(&records, &gazetteer));
        let (places, stations) = placed(&gazetteer, stations);

        let place_words: Vec<String> = places.iter().map(|p| place_words(&gazetteer, p)).collect();
        let station_words = stations
            .iter()
            .map(|s| {
                let mut own = searched(&format!("{} {} ", s.name, s.tags));
                own.push(' ');
                own += &place_words[s.place];
                // Its own country too, where it stands across a border.
                if s.country != places[s.place].country {
                    own.push(' ');
                    own += &searched(&country_words(&gazetteer, &s.country));
                }
                own
            })
            .collect();

        Directory {
            places,
            stations,
            place_words,
            station_words,
        }
    }
}
