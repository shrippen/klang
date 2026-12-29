//! The place names klang ships (`data/`, made by `tools/radio-places.py`): towns of
//! GeoNames, countries and US states of Natural Earth.

use std::collections::HashMap;

use serde::Deserialize;

const TOWNS: &str = include_str!("../data/towns.yaml");
const REGIONS: &str = include_str!("../data/regions.yaml");
const EARTH_KM: f32 = 6371.0;
/// Kilometres of a degree of latitude.
const DEGREE_KM: f32 = 111.2;

#[derive(Deserialize)]
struct Line(
    String,
    f32,
    f32,
    String,
    u32,
    #[serde(default)] Option<String>,
);

pub(crate) struct Town {
    pub name: String,
    pub german: Option<String>,
    pub at: (f32, f32),
    pub country: String,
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

#[derive(Deserialize)]
struct Regions {
    countries: HashMap<String, Country>,
    states: HashMap<String, State>,
}

pub(crate) struct Gazetteer {
    pub towns: Vec<Town>,
    /// The towns in each cell of one degree, so near ones are found at once.
    cells: HashMap<(i32, i32), Vec<usize>>,
    pub countries: HashMap<String, Country>,
    pub states: HashMap<String, State>,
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

impl Gazetteer {
    /// The shipped data is checked by the tests: it cannot fail to read.
    pub(crate) fn shipped() -> Gazetteer {
        let lines: Vec<Line> = serde_norway::from_str(TOWNS).expect("the shipped towns");
        let regions: Regions = serde_norway::from_str(REGIONS).expect("the shipped regions");
        let towns: Vec<Town> = lines
            .into_iter()
            .map(|Line(name, lat, lon, country, thousands, german)| Town {
                name,
                german,
                at: (lat, lon),
                country,
                thousands,
            })
            .collect();

        let mut cells: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, town) in towns.iter().enumerate() {
            cells.entry(cell(town.at)).or_default().push(i);
        }

        Gazetteer {
            towns,
            cells,
            countries: regions.countries,
            states: regions.states,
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

    /// The nearest town however far, of `country` if that has any.
    pub(crate) fn nearest(&self, at: (f32, f32), country: &str) -> Option<&Town> {
        let closest = |of: &str| {
            let towns = self.towns.iter();
            towns
                .filter(|town| of.is_empty() || town.country == of)
                .min_by(|a, b| distance(at, a.at).total_cmp(&distance(at, b.at)))
        };

        closest(country).or_else(|| closest(""))
    }
}
