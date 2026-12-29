//! One entry of the list, as far as klang needs it, and as the caller keeps it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Characters of a text at most; a longer one is cut.
const TEXT_MOST: usize = 200;
/// Bytes of an address at most; a longer one is no station.
const URL_MOST: usize = 2000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) homepage: String,
    /// ISO 3166-1, e.g. `DE`; "" if none.
    pub(crate) country: String,
    pub(crate) state: String,
    /// Latitude and longitude, as entered.
    pub(crate) at: Option<(f32, f32)>,
    /// Genres and the like, separated by commas.
    pub(crate) tags: String,
    pub(crate) codec: String,
    pub(crate) bitrate: u32,
    /// Times it was played lately.
    pub(crate) clicks: u32,
    pub(crate) hls: bool,
}

/// One line of text: no control characters, single spaces, not too long.
fn text(entry: &Value, key: &str) -> String {
    let raw = entry.get(key).and_then(Value::as_str).unwrap_or_default();
    let words: Vec<&str> = raw
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();

    words.join(" ").chars().take(TEXT_MOST).collect()
}

fn address(entry: &Value, key: &str) -> Option<String> {
    let url = entry.get(key).and_then(Value::as_str)?.trim();
    let usable = !url.is_empty() && url.len() <= URL_MOST && !url.contains(char::is_whitespace);

    usable.then(|| url.to_string())
}

fn number(entry: &Value, key: &str) -> u32 {
    let number = entry.get(key).and_then(Value::as_u64).unwrap_or_default();

    u32::try_from(number).unwrap_or(u32::MAX)
}

/// Both or none.
fn place(entry: &Value) -> Option<(f32, f32)> {
    let of = |key| entry.get(key).and_then(Value::as_f64).map(|v| v as f32);

    Some((of("geo_lat")?, of("geo_long")?))
}

impl Record {
    /// None for an entry without a name or an address.
    pub(crate) fn read(entry: &Value) -> Option<Record> {
        let url = address(entry, "url_resolved").or_else(|| address(entry, "url"))?;
        let (id, name) = (text(entry, "stationuuid"), text(entry, "name"));
        if id.is_empty() || name.is_empty() {
            return None;
        }

        Some(Record {
            id,
            name,
            url,
            homepage: text(entry, "homepage"),
            country: text(entry, "countrycode").to_ascii_uppercase(),
            state: text(entry, "state"),
            at: place(entry),
            tags: text(entry, "tags"),
            codec: text(entry, "codec").to_ascii_uppercase(),
            bitrate: number(entry, "bitrate"),
            clicks: number(entry, "clickcount"),
            hls: number(entry, "hls") != 0,
        })
    }
}
