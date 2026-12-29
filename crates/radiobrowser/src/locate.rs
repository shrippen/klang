//! Where a station is that gives no coordinates, going by what it says about itself. Wrong
//! is worse than "somewhere in": each rule rather says nothing.
//!
//! ```text
//!  name  "Radio Hamburg"   one town of its country, a whole word, not also something else
//!  state "Paris"           a large town, and no province that is much more than it
//!  state "Bayern"          a region: "somewhere in Bavaria"
//! ```

use crate::fold::words;
use crate::gazetteer::{Gazetteer, Town, distance};

/// Words of the longest town name looked for.
const LONGEST: usize = 4;
/// Smaller towns share their names with too much else.
const NAMED_FROM: u32 = 50;
/// A state says a town only of this size: smaller ones also name their districts.
const STATE_FROM: u32 = 500;
/// A second town of one name is in the way from this share of the first one's people.
const TWIN_SHARE: f32 = 0.1;
const TWIN_APART_KM: f32 = 30.0;
/// Name and state field contradict each other from this distance between their towns.
const DISPUTE_KM: f32 = 50.0;
/// Of a province named like a town, the share of people the town must hold to be meant.
const NAME_SHARE: f32 = 0.5;
const STATE_SHARE: f32 = 0.8;
/// Town names that are words of radio names as well.
const WORDS: [&str; 17] = [
    "essen", "nova", "energy", "classic", "mix", "hit", "best", "nice", "union", "gold", "mango",
    "split", "central", "most", "liberty", "paradise", "progress",
];
/// "East York" is not York, nor is "Plantation Key" Plantation.
const BEFORE: [&str; 12] = [
    "east", "west", "north", "south", "new", "fort", "port", "saint", "st", "lake", "mount", "bas",
];
const AFTER: [&str; 2] = ["key", "county"];

/// The ways `state` may name one area or town: `Catalunya [Cataluña]`,
/// `Valenciana, Comunidad`.
fn readings(state: &str) -> Vec<String> {
    let mut found = vec![state.to_string()];
    if let Some((head, inside)) = state.split_once('[') {
        found.push(head.trim().to_string());
        found.push(inside.trim_end_matches(']').trim().to_string());
    }
    if let Some((name, kind)) = state.split_once(", ") {
        found.push(format!("{kind} {name}"));
    }
    found.retain(|reading| !reading.is_empty());

    found
}

/// The area the state field names.
pub(crate) fn area<'a>(gazetteer: &'a Gazetteer, country: &str, state: &str) -> Option<&'a str> {
    readings(state)
        .iter()
        .find_map(|reading| gazetteer.area(country, reading))
}

/// The town that `spelling` means: the largest of that name, unless a second is near its
/// size, a word is meant, or a province of the name that is more than the town.
fn meant<'a>(
    gazetteer: &'a Gazetteer,
    country: &str,
    spelling: &str,
    share: f32,
) -> Option<&'a Town> {
    if WORDS.contains(&spelling) || gazetteer.country_names.contains(spelling) {
        return None;
    }
    let towns = gazetteer.named(country, spelling);
    let town = *towns.first()?;
    let twin = towns.get(1).is_some_and(|other| {
        other.thousands as f32 >= TWIN_SHARE * town.thousands as f32
            && distance(town.at, other.at) > TWIN_APART_KM
    });
    let province = gazetteer.area(country, spelling).is_some_and(|code| {
        let people = town.thousands as f32;
        let apart = gazetteer.people_apart(code, town.at, TWIN_APART_KM);
        town.area != code || people < share * (people + apart as f32)
    });

    (!twin && !province).then_some(town)
}

/// The one town a station's name names. Whether the state field agrees: `disputed`.
pub(crate) fn by_name<'a>(gazetteer: &'a Gazetteer, name: &str, country: &str) -> Option<&'a Town> {
    let words = words(name);
    let mut used = vec![false; words.len()];
    // Each town named: where its words begin, and how many they are.
    let mut found: Vec<(usize, usize)> = Vec::new();
    for count in (1..=LONGEST.min(words.len())).rev() {
        for from in 0..=words.len() - count {
            if used[from..from + count].iter().any(|&taken| taken) {
                continue;
            }
            let towns = gazetteer.named(country, &words[from..from + count].join(" "));
            if towns.is_empty() {
                continue;
            }
            used[from..from + count].fill(true);
            if towns[0].thousands >= NAMED_FROM {
                found.push((from, count));
            }
        }
    }
    let [(from, count)] = found[..] else {
        return None;
    };
    let before = from.checked_sub(1).map(|i| words[i].as_str());
    let after = words.get(from + count).map(String::as_str);
    if before.is_some_and(|w| BEFORE.contains(&w)) || after.is_some_and(|w| AFTER.contains(&w)) {
        return None;
    }

    meant(
        gazetteer,
        country,
        &words[from..from + count].join(" "),
        NAME_SHARE,
    )
}

/// Whether the state field says elsewhere than `town`: another region, or a town that is
/// far from it.
pub(crate) fn disputed(gazetteer: &Gazetteer, town: &Town, country: &str, state: &str) -> bool {
    if let Some(code) = area(gazetteer, country, state) {
        return town.area != code;
    }
    let said: Vec<&Town> = readings(state)
        .iter()
        .flat_map(|reading| gazetteer.named(country, &words(reading).join(" ")))
        .filter(|said| said.thousands >= NAMED_FROM)
        .collect();

    !said.is_empty() && said.iter().all(|s| distance(town.at, s.at) > DISPUTE_KM)
}

/// The large town the state field names.
pub(crate) fn by_state<'a>(
    gazetteer: &'a Gazetteer,
    country: &str,
    state: &str,
) -> Option<&'a Town> {
    readings(state).iter().find_map(|reading| {
        let spelling = words(reading).join(" ");
        meant(gazetteer, country, &spelling, STATE_SHARE).filter(|t| t.thousands >= STATE_FROM)
    })
}
