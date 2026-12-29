//! The stations in their places, and the search over them.

/// How a station's audio travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// https.
    Secure,
    /// http: others on the way can read and change it.
    Plain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    /// Radio Browser's `stationuuid`.
    pub id: String,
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
    Town,
    /// Not in a town klang knows: `name` is the nearest one.
    Near,
    /// Only the country: "somewhere in …".
    Country,
    /// Only a state of the USA.
    State,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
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
}

/// Small letters without accents, so "Zurich" finds "Zürich".
pub(crate) fn folded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'ď' | 'đ' => out.push('d'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => out.push('e'),
            'ğ' => out.push('g'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => out.push('i'),
            'ł' | 'ľ' => out.push('l'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => out.push('o'),
            'ř' => out.push('r'),
            'ś' | 'š' | 'ş' | 'ș' => out.push('s'),
            'ť' | 'ţ' | 'ț' => out.push('t'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'ź' | 'ż' | 'ž' => out.push('z'),
            'ß' => out.push_str("ss"),
            // The dot a Turkish capital İ leaves behind.
            '\u{307}' => {}
            other => out.push(other),
        }
    }

    out
}

fn holds(text: &str, words: &[&str]) -> bool {
    words.iter().all(|word| text.contains(word))
}

impl Directory {
    /// Places by their town or country, stations by name, genre, town or country: every
    /// word of `text` must be there. At most `most` of each.
    pub fn search(&self, text: &str, most: usize) -> Found {
        let text = folded(text);
        let words: Vec<&str> = text.split_whitespace().collect();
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
