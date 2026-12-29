//! The same station once: by its address, by its name and home page, or by its name (with or
//! without its broadcaster's sign) and the address without its query.

use std::collections::HashMap;

use crate::arrange::Spot;
use crate::fold::folded;
use crate::record::Record;

/// Bitrates above this are not better for a radio.
const RICH_KBPS: u32 = 320;
/// A broadcaster's short sign after the name, `Funk Kultur | DLF`: letters of it.
const TAG: std::ops::RangeInclusive<usize> = 2..=5;
/// Rates below this are part of a name: `Radio 4K`.
const LEAST_KBPS: u32 = 16;

/// Words that name a format, not the station.
fn is_format(word: &str) -> bool {
    const FORMATS: [&str; 14] = [
        "mp3", "aac", "aac+", "aacp", "he-aac", "ogg", "opus", "flac", "hq", "lq", "kbps",
        "kbit/s", "kbit", "kb/s",
    ];
    const RATES: [&str; 10] = [
        "24", "32", "48", "64", "96", "128", "160", "192", "256", "320",
    ];
    let word = word.to_ascii_lowercase();
    let number = word.trim_end_matches("kbps").trim_end_matches('k');

    FORMATS.contains(&word.as_str())
        || RATES.contains(&number)
        || (number.len() < word.len() && number.parse::<u32>().is_ok_and(|n| n >= LEAST_KBPS))
}

/// The name without the format at its end: `Funk | AAC 192k` is `Funk`. It is one only if
/// set apart by a sign or said in two words or more, so `Radio Opus` and `Radio 24` stay
/// names; and something must be left.
fn bare_name(name: &str) -> &str {
    let apart = |c: char| c.is_whitespace() || "|()[],;-_".contains(c);
    let mut end = name.len();
    let (mut words, mut format_seen) = (0, false);
    loop {
        let head = name[..end].trim_end_matches(apart);
        let from = head.rfind(apart).map_or(0, |i| i + 1);
        let word = &head[from..];
        if from == 0 || !is_format(word) {
            break;
        }
        format_seen |= word.parse::<u32>().is_err();
        words += 1;
        end = from;
    }
    let bare = name[..end].trim_end_matches(apart);
    let signed = name[bare.len()..].contains(|c: char| !c.is_alphanumeric() && c != ' ');
    if !format_seen || bare.is_empty() || !(signed || words > 1) {
        return name;
    }

    bare
}

/// The name without a broadcaster's sign: `Funk Kultur | DLF` is `Funk Kultur`.
fn untagged(name: &str) -> &str {
    let Some((head, tag)) = name.rsplit_once('|') else {
        return name;
    };
    let tag = tag.trim();
    let sign = TAG.contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_uppercase());

    match head.trim() {
        head if sign && !head.is_empty() => head,
        _ => name,
    }
}

/// An address without what two spellings of it differ by.
fn stream(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);

    rest.trim_end_matches(['/', ';'])
}

fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();

    host.trim_start_matches("www.")
}

/// The higher, the better its address is to play.
fn worth(record: &Record) -> (u8, bool, u32, u32) {
    let format = match record.codec.as_str() {
        "MP3" | "AAC" => 3,
        "OGG" | "OPUS" | "FLAC" => 2,
        // HE-AAC needs libfdk-aac on this computer.
        "AAC+" => 1,
        _ => 0,
    };
    let secure = record.url.starts_with("https://");

    (format, secure, record.bitrate.min(RICH_KBPS), record.clicks)
}

/// One station, however often and in however many formats it is listed.
pub(crate) struct Merged<'a> {
    pub best: &'a Record,
    pub spot: Spot,
    pub name: &'a str,
    pub clicks: u32,
    named_by: u32,
}

impl<'a> Merged<'a> {
    fn add(&mut self, record: &'a Record, spot: Spot) {
        self.clicks = self.clicks.saturating_add(record.clicks);
        if worth(record) > worth(self.best) {
            self.best = record;
        }
        if record.clicks > self.named_by {
            (self.name, self.named_by) = (bare_name(&record.name), record.clicks);
        }
        // A point says more than a region.
        if !matches!(self.spot, Spot::Point(..)) && matches!(spot, Spot::Point(..)) {
            self.spot = spot;
        }
    }
}

/// What two entries of one station share.
#[derive(Hash, PartialEq, Eq)]
enum Key<'a> {
    Address(&'a str, &'a str),
    /// Name, country, home page or else spot and state.
    Home(String, &'a str, String),
    /// Name without the broadcaster's sign, country, address up to its `?`.
    Path(String, &'a str, &'a str),
}

fn keys<'a>(record: &'a Record, spot: &Spot) -> [Key<'a>; 3] {
    let (address, country) = (stream(&record.url), record.country.as_str());
    let bare = bare_name(&record.name);
    let home = match host(&record.homepage) {
        "" => format!("{spot:?} {}", record.state),
        home => home.to_ascii_lowercase(),
    };
    let path = address.split('?').next().unwrap_or_default();

    [
        Key::Address(address, country),
        Key::Home(folded(bare), country, home),
        Key::Path(folded(untagged(bare)), country, path),
    ]
}

/// The first of the group `i` is in; `first` names for each entry an earlier one of its group.
fn root(first: &mut [usize], mut i: usize) -> usize {
    while first[i] != i {
        first[i] = first[first[i]];
        i = first[i];
    }

    i
}

/// The same address is the same station; so is the same name of the same country with the
/// same home page, or without one on the same spot in the same state; so is one path (the
/// address up to its `?`) with one name but for the sign: `Funk Kultur | DLF`. What shares
/// any of these with any of a group belongs to it.
pub(crate) fn merged(spotted: Vec<(&Record, Spot)>) -> Vec<Merged<'_>> {
    let mut first: Vec<usize> = (0..spotted.len()).collect();
    let mut seen: HashMap<Key, usize> = HashMap::new();
    for (i, (record, spot)) in spotted.iter().enumerate() {
        for key in keys(record, spot) {
            let other = *seen.entry(key).or_insert(i);
            let (a, b) = (root(&mut first, i), root(&mut first, other));
            first[a.max(b)] = a.min(b);
        }
    }

    let mut stations: Vec<Merged> = Vec::new();
    let mut groups: HashMap<usize, usize> = HashMap::new();
    for (i, (record, spot)) in spotted.into_iter().enumerate() {
        let group = *groups.entry(root(&mut first, i)).or_insert(stations.len());
        match stations.get_mut(group) {
            Some(station) => station.add(record, spot),
            None => stations.push(Merged {
                best: record,
                spot,
                name: bare_name(&record.name),
                clicks: record.clicks,
                named_by: record.clicks,
            }),
        }
    }

    stations
}
