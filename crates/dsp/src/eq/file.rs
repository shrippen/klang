//! Reads a headphone profile in the form of Equalizer APO's `ParametricEQ.txt`:
//! ```text
//! Preamp: -6.1 dB
//! Filter 1: ON PK Fc 1928 Hz Gain 3.5 dB Q 1.28
//! ```
//! `PK` a peak, `LSC`/`LS` and `HSC`/`HS` shelves; `OFF` filters and other lines are passed
//! over. Text in, values out: no file is opened here.

use super::ROOM;
use crate::settings::{Band, FilterKind};

/// The q of a shelf that names none.
const SHELF_Q: f32 = 0.707;

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub preamp_db: f32,
    pub bands: Vec<Band>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// No filter that is on: another kind of file.
    NoFilters,
    /// This many are on, more than there is room for.
    TooMany(usize),
    UnknownKind(String),
    /// The line of this number, from 1, does not read.
    Line(usize),
}

pub fn parse(text: &str) -> Result<Profile, Fault> {
    let mut profile = Profile {
        preamp_db: 0.0,
        bands: Vec::new(),
    };
    for (at, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let words: Vec<&str> = rest.split_whitespace().collect();
        let name = name.trim();

        if name == "Preamp" {
            let db = words.first().and_then(|word| number(word));
            profile.preamp_db = db.ok_or(Fault::Line(at + 1))?;
        } else if name.starts_with("Filter") {
            profile.bands.extend(filter(&words, at + 1)?);
        }
    }

    match profile.bands.len() {
        0 => Err(Fault::NoFilters),
        count if count > ROOM => Err(Fault::TooMany(count)),
        _ => Ok(profile),
    }
}

/// Leaves the bands there is room for, the first ones, and says how many were cut: for
/// profiles that list their bands by weight.
pub fn cut_to_room(bands: &mut Vec<Band>) -> usize {
    let cut = bands.len().saturating_sub(ROOM);
    bands.truncate(ROOM);
    cut
}

/// The band of a filter line's words, `ON PK Fc 1928 Hz Gain 3.5 dB Q 1.28`; none while it
/// is off.
fn filter(words: &[&str], line: usize) -> Result<Option<Band>, Fault> {
    let broken = Fault::Line(line);
    let (kind, rest) = match words {
        ["OFF", ..] => return Ok(None),
        ["ON", kind, rest @ ..] => (*kind, rest),
        _ => return Err(broken),
    };
    let kind = match kind {
        "PK" => FilterKind::Peak,
        "LSC" | "LS" => FilterKind::LowShelf,
        "HSC" | "HS" => FilterKind::HighShelf,
        other => return Err(Fault::UnknownKind(other.to_string())),
    };
    if rest.first() != Some(&"Fc") {
        return Err(broken);
    }
    let after = |name| {
        let at = rest.iter().position(|word| *word == name)?;
        number(rest.get(at + 1)?)
    };

    let q = match rest.contains(&"Q") {
        true => after("Q"),
        false => (kind != FilterKind::Peak).then_some(SHELF_Q),
    };
    match (after("Fc"), after("Gain"), q) {
        (Some(hz), Some(gain_db), Some(q)) if hz > 0.0 && q > 0.0 => Ok(Some(Band {
            kind,
            hz,
            gain_db,
            q,
        })),
        _ => Err(broken),
    }
}

fn number(word: &str) -> Option<f32> {
    word.parse().ok().filter(|value: &f32| value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(kind: FilterKind, hz: f32, gain_db: f32, q: f32) -> Band {
        Band {
            kind,
            hz,
            gain_db,
            q,
        }
    }

    #[test]
    fn a_profile_reads_without_its_filters_that_are_off() {
        let text = include_str!("../../fixtures/ParametricEQ.txt");
        let wanted = Profile {
            preamp_db: -4.2,
            bands: vec![
                band(FilterKind::LowShelf, 90.0, 4.0, 0.7),
                band(FilterKind::Peak, 1500.0, -2.5, 1.4),
                band(FilterKind::HighShelf, 9000.0, 1.5, 0.7),
            ],
        };
        assert_eq!(parse(text), Ok(wanted));
    }

    #[test]
    fn short_names_a_shelf_without_q_and_no_preamp() {
        let text = "\u{feff}# made up\r\nFilter: ON LS Fc 100 Hz Gain 2 dB\r\n\
                    Filter 2: ON HS Fc 8000 Hz Gain -1 dB\r\nFilter 3: OFF None\r\n";
        let wanted = Profile {
            preamp_db: 0.0,
            bands: vec![
                band(FilterKind::LowShelf, 100.0, 2.0, SHELF_Q),
                band(FilterKind::HighShelf, 8000.0, -1.0, SHELF_Q),
            ],
        };
        assert_eq!(parse(text), Ok(wanted));
    }

    #[test]
    fn what_cannot_be_taken_is_said() {
        let peak = "Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n";
        assert_eq!(parse(""), Err(Fault::NoFilters));
        assert_eq!(parse("Preamp: -3 dB\nhello"), Err(Fault::NoFilters));
        assert_eq!(parse(&peak.repeat(ROOM)).map(|p| p.bands.len()), Ok(ROOM));
        assert_eq!(parse(&peak.repeat(ROOM + 1)), Err(Fault::TooMany(ROOM + 1)));
        assert_eq!(
            parse("Filter 1: ON BP Fc 100 Hz Q 1"),
            Err(Fault::UnknownKind("BP".into()))
        );
        for broken in [
            "Filter 1: ON PK Fc 100 Hz Gain 1 dB",
            "Filter 1: ON PK Fc 100 Hz Q 1",
            "Filter 1: ON PK Fc x Hz Gain 1 dB Q 1",
            "Filter 1: ON PK Fc 0 Hz Gain 1 dB Q 1",
            "Filter 1: ON PK Fc 100 Hz Gain inf dB Q 1",
            "Filter 1: ON LSC 12 dB Fc 100 Hz Gain 1 dB",
            "Filter 1: PK Fc 100 Hz",
            "Preamp: loud",
        ] {
            let text = format!("{peak}{broken}");
            assert_eq!(parse(&text), Err(Fault::Line(2)), "{broken}");
        }
    }
}
