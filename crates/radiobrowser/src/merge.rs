//! The same station once: by its name together with its address or its home page.

use std::collections::HashMap;

use crate::arrange::Spot;
use crate::fold::{folded, words};
use crate::record::Record;

/// Another entry of a station than the most heard one is preferred only with at
/// least this share of its plays, one in so many: anyone may enter a station.
const TRUSTED_SHARE: u32 = 10;
/// And with at least so many of its own: a tenth of a few is soon faked.
const TRUSTED_CLICKS: u32 = 100;
/// With at least one in so many of its plays an entry is as good as the most heard one,
/// however few those are: a half.
const NEARLY_AS_HEARD: u32 = 2;
/// The one port an https address is taken for the http one on.
const HTTPS_PORT: &str = "443";
/// Bitrates above this are not better for a radio.
const RICH_KBPS: u32 = 320;
/// A broadcaster's short sign after the name, `Funk Kultur | DLF`: letters of it.
const TAG: std::ops::RangeInclusive<usize> = 2..=5;
/// Rates below this are part of a name: `Radio 4K`.
const LEAST_KBPS: u32 = 16;
/// Words a name may carry or leave out: `Radio SRF 3` is `SRF3 FM`.
const FILLERS: [&str; 2] = ["radio", "fm"];
/// A path that ends so names one stream, whatever stands after its `?`.
const AUDIO_FILES: [&str; 5] = [".mp3", ".aac", ".ogg", ".opus", ".flac"];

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

/// What may set a part of a name apart, besides spaces.
fn apart(c: char) -> bool {
    c.is_whitespace() || "|()[],;-_".contains(c)
}

/// Where the last part begins that a sign sets apart: a bracket, a bar, a comma, ` - `.
fn last_part(name: &str) -> Option<usize> {
    let sign = name.rfind(['(', '[', '|', ',', ';']);

    sign.max(name.rfind(" - "))
}

/// Whether a part says nothing but the format: `(OPUS 24 kbit/s)`, not `| 24`.
fn format_only(part: &str) -> bool {
    let words = part.split(apart).filter(|word| !word.is_empty());
    let mut said = words.clone();

    words.clone().all(is_format) && said.any(|word| word.parse::<u32>().is_err())
}

/// Where the words of a format begin at the end of a name without a sign: `MP3 128k`. Two
/// of them at least, and none that is a word of names too (`Opus`, `HQ`, a bare number).
fn format_words(name: &str) -> Option<usize> {
    const PLAIN: [&str; 9] = [
        "mp3", "aac", "aac+", "aacp", "he-aac", "kbps", "kbit/s", "kbit", "kb/s",
    ];
    const UNITS: [&str; 4] = ["kbps", "kbit/s", "kbit", "kb/s"];
    let (mut end, mut count, mut unit_follows) = (name.len(), 0, false);
    loop {
        let head = name[..end].trim_end();
        let from = head.rfind(' ').map_or(0, |i| i + 1);
        let word = head[from..].to_ascii_lowercase();
        let number = word.trim_end_matches("kbps").trim_end_matches('k');
        let rate = number.parse::<u32>().is_ok_and(|n| n >= LEAST_KBPS)
            && (number.len() < word.len() || unit_follows);
        if from == 0 || !(rate || PLAIN.contains(&word.as_str())) {
            break;
        }
        unit_follows = UNITS.contains(&word.as_str());
        count += 1;
        end = from;
    }

    (count > 1).then_some(end)
}

/// The name without the format at its end: `Funk | AAC 192k` is `Funk`. In doubt it stays
/// (`Rock-Opus`, `Radio 24 MP3`), and something must be left.
fn bare_name(name: &str) -> &str {
    let mut rest = name;
    while let Some(at) = last_part(rest.trim_end_matches(apart)) {
        if !format_only(&rest[at..]) {
            break;
        }
        rest = rest[..at].trim_end_matches(apart);
    }
    if let Some(at) = format_words(rest) {
        rest = rest[..at].trim_end_matches(apart);
    }

    if rest.is_empty() { name } else { rest }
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

/// A home page as a whole, not only its host: many stations have their page on one host
/// (`facebook.com/a`, `facebook.com/b`).
fn page(address: &str) -> String {
    let small = address.to_ascii_lowercase();
    let rest = small.split_once("://").map_or(&*small, |(_, rest)| rest);
    let rest = rest.split('#').next().unwrap_or_default();

    rest.trim_start_matches("www.")
        .trim_end_matches('/')
        .to_string()
}

/// The address up to its `?` if that names an audio file, else whole: `play?id=1` and
/// `play?id=2` are two streams.
fn file(address: &str) -> &str {
    let path = address.split('?').next().unwrap_or_default();
    let named = AUDIO_FILES.iter().any(|end| path.ends_with(end));

    if named { path } else { address }
}

/// The parts after the `?` that give a number (`id=1`), where the path is no audio file:
/// they tell one station of a server from another.
fn numbers(address: &str) -> Vec<&str> {
    if file(address) != address {
        return Vec::new();
    }
    let query = address.split_once('?').map_or("", |(_, query)| query);
    let number = |part: &&str| {
        part.split_once('=')
            .is_some_and(|(_, v)| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    };

    query.split('&').filter(number).collect()
}

/// The words of a name that tell it from others, run together: `Radio SRF 3` is `srf3`.
fn core(name: &str) -> String {
    let all = words(name);
    let telling: String = all
        .iter()
        .filter(|word| !FILLERS.contains(&word.as_str()))
        .map(String::as_str)
        .collect();

    if telling.is_empty() {
        all.concat()
    } else {
        telling
    }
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

/// The first of the highest by `key`.
fn highest<'a, K: PartialOrd>(
    entries: impl Iterator<Item = &'a Record>,
    key: impl Fn(&Record) -> K,
) -> Option<&'a Record> {
    entries.reduce(|best, next| if key(next) > key(best) { next } else { best })
}

/// The port written in an address.
fn port(url: &str) -> Option<&str> {
    let authority = stream(url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    // The colons of `[::1]` are the address's.
    let after = host.rsplit(']').next().unwrap_or_default();

    after.split_once(':').map(|(_, port)| port)
}

/// Whether `url` is `heard` in another spelling. https in place of http only where that can
/// be expected to answer.
fn respelled(url: &str, heard: &str) -> bool {
    let upgraded = url.starts_with("https://") && !heard.starts_with("https://");

    stream(url) == stream(heard) && (!upgraded || port(url).is_none_or(|port| port == HTTPS_PORT))
}

/// The entry to play: the best address among those that can be taken for the station's,
/// which are the most heard one, its own address in another spelling, those with half its
/// plays, and those with a fair share of them. The host proves nothing: at a streaming service
/// anyone has one. Where nobody has played any, there is none to protect: all of them.
fn playing<'a>(entries: &[&'a Record]) -> Option<&'a Record> {
    let heard = highest(entries.iter().copied(), |r| (r.clicks, worth(r)))?;
    let trusted = |r: &&Record| {
        let shared =
            r.clicks >= TRUSTED_CLICKS && r.clicks.saturating_mul(TRUSTED_SHARE) >= heard.clicks;

        let near = r.clicks.saturating_mul(NEARLY_AS_HEARD) >= heard.clicks;

        near || shared || respelled(&r.url, &heard.url)
    };

    highest(entries.iter().copied().filter(trusted), worth)
}

/// One station, however often and in however many formats it is listed.
pub(crate) struct Merged<'a> {
    /// The entry to play, set once all are in.
    pub best: &'a Record,
    pub spot: Spot,
    pub name: &'a str,
    pub clicks: u32,
    /// Every one of them, `best` among them.
    pub entries: Vec<&'a Record>,
    named_by: u32,
}

impl<'a> Merged<'a> {
    fn add(&mut self, record: &'a Record, spot: Spot) {
        self.clicks = self.clicks.saturating_add(record.clicks);
        self.entries.push(record);
        if record.clicks > self.named_by {
            (self.name, self.named_by) = (bare_name(&record.name), record.clicks);
        }
        // A point says more than a region.
        if !matches!(self.spot, Spot::Point(..)) && matches!(spot, Spot::Point(..)) {
            self.spot = spot;
        }
    }
}

/// What two entries of one station share. Each holds the name, so no chain of them joins
/// two names: an entry with another station's address does not tie the two.
#[derive(Hash, PartialEq, Eq)]
enum Key<'a> {
    /// Telling words, country, address (of an audio file: up to its `?`).
    Address(String, &'a str, &'a str),
    /// Name, country, home page or else spot and state, numbers after the `?`.
    Home(String, &'a str, String, Vec<&'a str>),
}

fn keys<'a>(record: &'a Record, spot: &Spot) -> [Key<'a>; 2] {
    let country = record.country.as_str();
    let bare = bare_name(&record.name);
    let address = stream(&record.url);
    let home = match page(&record.homepage) {
        page if page.is_empty() => format!("{spot:?} {}", record.state),
        page => page,
    };

    [
        Key::Address(core(untagged(bare)), country, file(address)),
        Key::Home(folded(bare), country, home, numbers(address)),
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

/// The same station: one address with one name (but for `Radio`, `FM`, spaces and the
/// broadcaster's sign), or one name with one home page, or without one on the same spot in
/// the same state (never two numbers after the `?`). What shares any of these with any of a group belongs to it. In doubt
/// two entries stay.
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
                entries: vec![record],
                named_by: record.clicks,
            }),
        }
    }

    for station in &mut stations {
        station.best = playing(&station.entries).unwrap_or(station.best);
    }

    stations
}
