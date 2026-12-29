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

/// Characters that turn the writing direction or cannot be seen.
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

/// Without HTML tags: `<b>Radio</b>` is `Radio`, `I <3 Radio` stays. Each `>` closes the
/// nearest tag open before it, so `<<b>b>` leaves none behind.
fn untagged(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    // Where each `<` stands in `out`.
    let mut open = Vec::new();
    for c in raw.chars().filter(|&c| !hidden(c)) {
        if c == '<' {
            open.push(out.len());
        }
        let tag = (c == '>').then(|| closed(&out, &mut open)).flatten();
        match tag {
            Some(from) => out.truncate(from),
            None => out.push(c),
        }
    }

    out
}

/// Where the tag begins that a `>` after `text` ends; a `<` that begins none is dropped.
fn closed(text: &str, open: &mut Vec<usize>) -> Option<usize> {
    while let Some(from) = open.pop() {
        let named = |c: char| c.is_ascii_alphabetic() || c == '/' || c == '!';
        if text[from + 1..].starts_with(named) {
            return Some(from);
        }
    }

    None
}

/// One line of plain text: no tags or control characters, single spaces, not too long.
fn text(entry: &Value, key: &str) -> String {
    let raw = entry.get(key).and_then(Value::as_str).unwrap_or_default();
    let plain = untagged(raw);
    let words: Vec<&str> = plain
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

/// Whether latitude and longitude name a point on the globe.
pub(crate) fn on_globe(lat: f32, lon: f32) -> bool {
    lat.abs() <= 90.0 && lon.abs() <= 180.0
}

/// Both or none, and on the globe: what is not cannot be kept and read back.
fn place(entry: &Value) -> Option<(f32, f32)> {
    let of = |key| entry.get(key).and_then(Value::as_f64).map(|v| v as f32);
    let (lat, lon) = (of("geo_lat")?, of("geo_long")?);

    on_globe(lat, lon).then_some((lat, lon))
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
