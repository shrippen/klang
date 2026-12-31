//! The lines of OPRA's file, each `{"type", "id", "data"}`: a vendor, a product or an EQ of a
//! product, in any order. Lines and kinds that do not read are passed over.
//!
//! ```text
//! {"type":"eq","id":"…","data":{"author":"…","details":"…","product_id":"acme::one",
//!   "parameters":{"gain_db":-5.5,"bands":[{"type":"peak_dip","frequency":980,…}]}}}
//! ```

use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufRead, Read};

use klang_dsp::eq::file::cut_to_room;
use klang_dsp::settings::{Band, FilterKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Many times the longest line of 2026 (1.6 kB); a longer one is passed over.
const LINE_BYTES: u64 = 64 * 1024;
/// A name is cut to this: the longest of 2026 has 71 characters.
const NAME_CHARS: usize = 120;
/// Entries of one kind that are read: twenty times those of 2026.
const MOST_ENTRIES: usize = 250_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Headphone {
    pub id: String,
    pub vendor: String,
    pub model: String,
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Who made the curve; OPRA asks that they are named.
    pub author: String,
    /// E.g. "Measured by … • … Target"; "" if not said.
    pub details: String,
    pub preamp_db: f32,
    /// The bands klang's equalizer takes, in OPRA's order: the most telling first.
    pub bands: Vec<Band>,
    /// Bands left out beyond those there is room for.
    pub cut: usize,
    /// Kinds of bands left out as klang's profiles have none such, e.g. "low_pass".
    pub unknown: Vec<String>,
}

/// What the lines said so far, joined at the end.
#[derive(Default)]
struct Entries {
    vendors: HashMap<String, String>,
    /// Id to vendor id and model.
    products: BTreeMap<String, (String, String)>,
    profiles: HashMap<String, Vec<Profile>>,
    count: usize,
}

impl Entries {
    fn add(&mut self, line: &[u8]) {
        let Ok(entry) = serde_json::from_slice::<Value>(line) else {
            return;
        };
        let data = &entry["data"];
        let id = entry["id"].as_str().unwrap_or_default();
        match entry["type"].as_str() {
            Some("vendor") => {
                let name = text(&data["name"]);
                self.vendors.insert(id.to_string(), name);
            }
            Some("product") => {
                let vendor = data["vendor_id"].as_str().unwrap_or_default();
                let model = text(&data["name"]);
                if !id.is_empty() && !model.is_empty() {
                    let product = (vendor.to_string(), model);
                    self.products.insert(id.to_string(), product);
                }
            }
            Some("eq") => {
                let product = data["product_id"].as_str().unwrap_or_default();
                if let Some(profile) = profile(data) {
                    let of = self.profiles.entry(product.to_string()).or_default();
                    of.push(profile);
                }
            }
            _ => return,
        }
        self.count += 1;
    }

    /// The products with a profile, by vendor and model.
    fn joined(mut self) -> Vec<Headphone> {
        let vendors = self.vendors;
        let mut list: Vec<Headphone> = self
            .products
            .into_iter()
            .filter_map(|(id, (vendor, model))| {
                let profiles = self.profiles.remove(&id)?;
                let vendor = vendors.get(&vendor).cloned().unwrap_or_default();
                Some(Headphone {
                    id,
                    vendor,
                    model,
                    profiles,
                })
            })
            .collect();
        list.sort_by(|a, b| (&a.vendor, &a.model).cmp(&(&b.vendor, &b.model)));

        list
    }
}

/// The headphones with a profile klang can use, by vendor and model. Never holds more of
/// `from` than one line.
pub fn parse(mut from: impl BufRead) -> io::Result<Vec<Headphone>> {
    let mut entries = Entries::default();
    let mut line = Vec::new();
    // Within a line that is too long: its rest is dropped too.
    let mut skipping = false;
    while entries.count < MOST_ENTRIES {
        line.clear();
        if (&mut from).take(LINE_BYTES).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let whole = line.ends_with(b"\n") || (line.len() as u64) < LINE_BYTES;
        if whole && !skipping {
            entries.add(&line);
        }
        skipping = !whole;
    }

    Ok(entries.joined())
}

/// Characters that turn the writing direction or cannot be seen, as for Radio Browser's
/// texts; the client crates do not know each other.
fn hidden(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

/// One line of plain text: nothing hidden, single spaces, not too long.
fn text(value: &Value) -> String {
    let raw = value.as_str().unwrap_or_default();
    let shown: String = raw.chars().filter(|c| !hidden(*c)).collect();
    let words: Vec<&str> = shown
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();

    words.join(" ").chars().take(NAME_CHARS).collect()
}

/// None without an author, to be named, or without a band klang can use.
fn profile(data: &Value) -> Option<Profile> {
    let author = text(&data["author"]);
    let parameters = &data["parameters"];
    let mut bands = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for entry in parameters["bands"].as_array()? {
        match band(entry) {
            Some(band) => bands.push(band),
            None => {
                let kind = text(&entry["type"]);
                if !unknown.contains(&kind) {
                    unknown.push(kind);
                }
            }
        }
    }
    let cut = cut_to_room(&mut bands);
    if author.is_empty() || bands.is_empty() {
        return None;
    }

    Some(Profile {
        author,
        details: text(&data["details"]),
        preamp_db: number(&parameters["gain_db"]).unwrap_or(0.0),
        bands,
        cut,
        unknown,
    })
}

/// A peak or a shelf, the kinds of a profile file; none for another or a broken one.
fn band(entry: &Value) -> Option<Band> {
    let kind = match entry["type"].as_str()? {
        "peak_dip" => FilterKind::Peak,
        "low_shelf" => FilterKind::LowShelf,
        "high_shelf" => FilterKind::HighShelf,
        _ => return None,
    };

    Some(Band {
        kind,
        hz: number(&entry["frequency"]).filter(|hz| *hz > 0.0)?,
        gain_db: number(&entry["gain_db"])?,
        q: number(&entry["q"]).filter(|q| *q > 0.0)?,
    })
}

fn number(value: &Value) -> Option<f32> {
    let value = value.as_f64()? as f32;

    value.is_finite().then_some(value)
}
