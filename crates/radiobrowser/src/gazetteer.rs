//! The place names klang ships (`data/`, made by `tools/radio-places.py`): towns and
//! regions of GeoNames, countries and US states of Natural Earth.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::fold::words;

const TOWNS: &str = include_str!("../data/towns.yaml");
const REGIONS: &str = include_str!("../data/regions.yaml");
const EARTH_KM: f32 = 6371.0;
/// Kilometres of a degree of latitude.
const DEGREE_KM: f32 = 111.2;
/// A large town is also found without what tells it from others: "Frankfurt am Main".
const SHORT_FROM: u32 = 100;
const SHORT_BEFORE: [&str; 3] = [" am ", " an der ", " ("];
/// "New York City" is also "New York", from this size on.
const CITY_FROM: u32 = 1000;
/// What a region's name may carry besides it: "Córdoba Province".
const KINDS: [&str; 6] = [
    " province",
    " district",
    " region",
    " county",
    " department",
    " governorate",
];

/// name, latitude, longitude, country, area, thousands of people, German name.
#[derive(Deserialize)]
struct Line(
    String,
    f32,
    f32,
    String,
    String,
    u32,
    #[serde(default)] Option<String>,
);

pub(crate) struct Town {
    pub name: String,
    pub german: Option<String>,
    pub at: (f32, f32),
    pub country: String,
    /// The first-level area it lies in, e.g. `DE.02`.
    pub area: String,
    pub thousands: u32,
}

#[derive(Deserialize)]
pub(crate) struct Country {
    pub name: String,
    pub german: String,
    /// Where its light stands.
    pub at: (f32, f32),
    /// About how wide it is, in kilometres.
    pub size: f32,
    /// The points a geocoder may take for its middle.
    pub middles: Vec<(f32, f32)>,
}

#[derive(Deserialize)]
pub(crate) struct State {
    pub german: String,
    pub at: (f32, f32),
}

/// A German Land, a Spanish community, a state of the USA.
#[derive(Deserialize)]
pub(crate) struct Area {
    pub name: String,
    pub german: String,
    pub at: (f32, f32),
    /// Its names in other languages.
    also: Vec<String>,
}

#[derive(Deserialize)]
struct Regions {
    countries: HashMap<String, Country>,
    states: HashMap<String, State>,
    areas: HashMap<String, Area>,
}

pub(crate) struct Gazetteer {
    pub towns: Vec<Town>,
    /// The towns in each cell of one degree, so near ones are found at once.
    cells: HashMap<(i32, i32), Vec<usize>>,
    pub countries: HashMap<String, Country>,
    pub states: HashMap<String, State>,
    pub areas: HashMap<String, Area>,
    /// The towns of a country by each way to write them.
    named: HashMap<(String, String), Vec<usize>>,
    /// The area of a country by each way to write it.
    area_named: HashMap<(String, String), String>,
    /// The towns of each area.
    area_towns: HashMap<String, Vec<usize>>,
    pub country_names: HashSet<String>,
}

/// Kilometres between two points (latitude, longitude).
pub(crate) fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (lat_a, lat_b) = (a.0.to_radians(), b.0.to_radians());
    let half_lat = (lat_b - lat_a) / 2.0;
    let half_lon = (b.1 - a.1).to_radians() / 2.0;
    let chord = half_lat.sin().powi(2) + lat_a.cos() * lat_b.cos() * half_lon.sin().powi(2);

    2.0 * EARTH_KM * chord.sqrt().min(1.0).asin()
}

fn cell(at: (f32, f32)) -> (i32, i32) {
    (at.0.floor() as i32, at.1.floor() as i32)
}

/// The cells that may hold points within `km` of `at`, also across the date line.
pub(crate) fn cells_near(at: (f32, f32), km: f32) -> impl Iterator<Item = (i32, i32)> {
    let (lat, lon) = cell(at);
    let high = (km / DEGREE_KM).ceil() as i32;
    let narrow = at.0.to_radians().cos().max(0.05);
    let wide = ((km / DEGREE_KM / narrow).ceil() as i32).min(180);

    (lat - high..=lat + high).flat_map(move |lat| {
        (lon - wide..=lon + wide).map(move |lon| (lat, (lon + 180).rem_euclid(360) - 180))
    })
}

/// Every way a town is written, as words.
fn spellings(town: &Town) -> HashSet<String> {
    let mut found = HashSet::new();
    for name in [Some(&town.name), town.german.as_ref()]
        .into_iter()
        .flatten()
    {
        found.insert(words(name).join(" "));
        if town.thousands >= SHORT_FROM {
            let short = SHORT_BEFORE.iter().filter_map(|cut| name.split_once(cut));
            found.extend(short.map(|(head, _)| words(head).join(" ")));
        }
        if town.thousands >= CITY_FROM
            && let Some(head) = name.strip_suffix(" City")
        {
            found.insert(words(head).join(" "));
        }
    }
    found.remove("");

    found
}

fn area_spelling(name: &str) -> String {
    let small = name.to_lowercase();
    let bare = KINDS.iter().find_map(|kind| small.strip_suffix(kind));

    words(bare.unwrap_or(&small)).join(" ")
}

/// The area of a country by each way to write it. Two of one name: the same one every
/// time, one that is called so before one that is also called so, then by code.
fn area_names(areas: &HashMap<String, Area>) -> HashMap<(String, String), String> {
    let mut codes: Vec<&String> = areas.keys().collect();
    codes.sort();
    let own = codes
        .iter()
        .flat_map(|&code| [(code, &areas[code].name), (code, &areas[code].german)]);
    let other = codes
        .iter()
        .flat_map(|&code| areas[code].also.iter().map(move |name| (code, name)));

    let mut named = HashMap::new();
    for (code, name) in own.chain(other) {
        let country = code.split('.').next().unwrap_or_default();
        let of = (country.to_string(), area_spelling(name));
        named.entry(of).or_insert_with(|| code.clone());
    }

    named
}

impl Gazetteer {
    /// The shipped data is checked by the tests: it cannot fail to read.
    pub(crate) fn shipped() -> Gazetteer {
        let lines: Vec<Line> = serde_norway::from_str(TOWNS).expect("the shipped towns");
        let regions: Regions = serde_norway::from_str(REGIONS).expect("the shipped regions");
        let towns: Vec<Town> = lines
            .into_iter()
            .map(
                |Line(name, lat, lon, country, area, thousands, german)| Town {
                    name,
                    german,
                    at: (lat, lon),
                    area: format!("{country}.{area}"),
                    country,
                    thousands,
                },
            )
            .collect();

        let mut cells: HashMap<_, Vec<usize>> = HashMap::new();
        let mut named: HashMap<_, Vec<usize>> = HashMap::new();
        let mut area_towns: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, town) in towns.iter().enumerate() {
            cells.entry(cell(town.at)).or_default().push(i);
            for spelling in spellings(town) {
                let of = (town.country.clone(), spelling);
                named.entry(of).or_default().push(i);
            }
            area_towns.entry(town.area.clone()).or_default().push(i);
        }

        let area_named = area_names(&regions.areas);
        let country_names = regions
            .countries
            .values()
            .flat_map(|c| [&c.name, &c.german])
            .map(|name| words(name).join(" "))
            .collect();

        Gazetteer {
            towns,
            cells,
            countries: regions.countries,
            states: regions.states,
            areas: regions.areas,
            named,
            area_named,
            area_towns,
            country_names,
        }
    }

    /// The towns within `km` of `at`, with their distance.
    pub(crate) fn within(&self, at: (f32, f32), km: f32) -> impl Iterator<Item = (&Town, f32)> {
        cells_near(at, km)
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .map(move |&i| (&self.towns[i], distance(at, self.towns[i].at)))
            .filter(move |(_, far)| *far <= km)
    }

    /// The nearest town within `km`, of `country` unless that is "".
    pub(crate) fn nearest(&self, at: (f32, f32), country: &str, km: f32) -> Option<&Town> {
        let closest = |of: &str| {
            self.within(at, km)
                .filter(|(town, _)| of.is_empty() || town.country == of)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(town, _)| town)
        };

        closest(country)
    }

    /// The towns of `country` written `words`, the largest first.
    pub(crate) fn named(&self, country: &str, words: &str) -> Vec<&Town> {
        let of = (country.to_string(), words.to_string());
        let mut towns: Vec<&Town> = self
            .named
            .get(&of)
            .into_iter()
            .flatten()
            .map(|&i| &self.towns[i])
            .collect();
        towns.sort_by_key(|town| std::cmp::Reverse(town.thousands));

        towns
    }

    /// The code of the area of `country` called `name`.
    pub(crate) fn area(&self, country: &str, name: &str) -> Option<&str> {
        let of = (country.to_string(), area_spelling(name));

        self.area_named.get(&of).map(String::as_str)
    }

    /// Thousands of people in the towns of the area `code` farther than `km` from `at`:
    /// those nearer are its quarters and suburbs.
    pub(crate) fn people_apart(&self, code: &str, at: (f32, f32), km: f32) -> u32 {
        let towns = self.area_towns.get(code).into_iter().flatten();

        towns
            .map(|&i| &self.towns[i])
            .filter(|town| distance(at, town.at) > km)
            .map(|town| town.thousands)
            .sum()
    }
}
