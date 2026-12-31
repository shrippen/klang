//! A song as Navidrome's own API gives it, told as the Subsonic API tells it
//! (`server/subsonic/helpers.go`), so that one song is the same from either.
//!
//! Two things rest on the server's defaults, which its own API does not tell: subtitle and
//! album version are written behind title and album, and a song's own picture is used.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::release::{each, lenient};
use super::{RawGenre, cover};
use crate::model::{Contributor, Movement, Person, ReplayGain, Song};

const ARTIST_ROLE: &str = "artist";
const ALBUM_ARTIST_ROLE: &str = "albumartist";
const BRACKETS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawNativeSong {
    id: String,
    title: String,
    artist: String,
    album: String,
    album_id: String,
    /// Seconds, with a fraction.
    duration: f64,
    suffix: String,
    bit_rate: Option<u32>,
    sample_rate: Option<u32>,
    bit_depth: Option<u32>,
    channels: Option<u32>,
    track_number: Option<u32>,
    disc_number: Option<u32>,
    year: Option<u32>,
    genre: Option<String>,
    #[serde(deserialize_with = "each")]
    genres: Vec<RawGenre>,
    participants: BTreeMap<String, Vec<RawParticipant>>,
    tags: Tags,
    bpm: Option<u32>,
    play_count: u32,
    play_date: Option<String>,
    starred: bool,
    rating: u8,
    rg_track_gain: Option<f32>,
    rg_album_gain: Option<f32>,
    rg_track_peak: Option<f32>,
    rg_album_peak: Option<f32>,
    has_cover_art: bool,
    image_absent: bool,
    /// Of the song's picture: a changed one gets a new name.
    image_hash: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawParticipant {
    id: String,
    name: String,
    sub_role: Option<String>,
}

/// The file's tags klang reads; from files, so an odd shape is left out.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Tags {
    #[serde(deserialize_with = "lenient")]
    subtitle: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    albumversion: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    work: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    movementname: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    movement: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    movementtotal: Vec<String>,
}

impl From<RawNativeSong> for Song {
    fn from(mut raw: RawNativeSong) -> Self {
        let gain = ReplayGain {
            track_db: raw.rg_track_gain,
            album_db: raw.rg_album_gain,
            track_peak: raw.rg_track_peak,
            album_peak: raw.rg_album_peak,
        };
        let picture = picture(&raw);
        let artists = people(raw.participants.remove(ARTIST_ROLE));
        let album_artists = people(raw.participants.remove(ALBUM_ARTIST_ROLE));

        Song {
            title: behind(raw.title, raw.tags.subtitle.first()),
            album: behind(raw.album, raw.tags.albumversion.first()),
            movements: movements(&raw.tags),
            works: raw.tags.work,
            id: raw.id,
            artist: raw.artist,
            album_id: raw.album_id,
            duration_s: raw.duration as u32,
            suffix: raw.suffix,
            // Servers write 0 for what they do not know.
            bit_rate: raw.bit_rate.filter(|n| *n > 0),
            sampling_rate: raw.sample_rate.filter(|n| *n > 0),
            bit_depth: raw.bit_depth.filter(|n| *n > 0),
            channels: raw.channels.filter(|n| *n > 0),
            // Subsonic leaves these out where the other writes 0 or nothing.
            track: raw.track_number.filter(|n| *n > 0),
            disc: raw.disc_number.filter(|n| *n > 0),
            year: raw.year.filter(|n| *n > 0),
            genre: raw.genre.filter(|genre| !genre.is_empty()),
            genres: raw.genres.into_iter().map(|genre| genre.name).collect(),
            artists,
            album_artists,
            contributors: contributors(raw.participants),
            bpm: raw.bpm.filter(|bpm| *bpm > 0),
            play_count: raw.play_count,
            played: raw.play_date.filter(|_| raw.play_count > 0),
            starred: raw.starred,
            rating: raw.rating,
            gain: (gain != ReplayGain::default()).then_some(gain),
            cover: cover(picture),
        }
    }
}

/// The id of the cover as the server names it: the song's own picture, else its disc's,
/// else its album's. The picture's hash follows the id; `image_hash` is that of the song's
/// own picture, else of the album's.
fn picture(raw: &RawNativeSong) -> Option<String> {
    if raw.image_absent {
        return None;
    }
    let id = match raw.disc_number {
        _ if raw.has_cover_art => format!("mf-{}", raw.id),
        _ if raw.album_id.is_empty() => return None,
        Some(disc) if disc > 0 => format!("dc-{}:{disc}", raw.album_id),
        _ => format!("al-{}", raw.album_id),
    };
    match raw.image_hash.is_empty() {
        true => Some(id),
        false => Some(format!("{id}_{}", raw.image_hash)),
    }
}

fn people(of: Option<Vec<RawParticipant>>) -> Vec<Person> {
    let person = |one: RawParticipant| Person {
        id: one.id,
        name: one.name,
    };
    of.unwrap_or_default().into_iter().map(person).collect()
}

fn contributors(roles: BTreeMap<String, Vec<RawParticipant>>) -> Vec<Contributor> {
    let of_role = |(role, people): (String, Vec<RawParticipant>)| {
        people.into_iter().map(move |one| Contributor {
            role: role.clone(),
            sub_role: one.sub_role.filter(|sub| !sub.is_empty()),
            person: Person {
                id: one.id,
                name: one.name,
            },
        })
    };
    roles.into_iter().flat_map(of_role).collect()
}

/// `base` with `extra` in brackets behind it, as the server writes it: `Song (Live)`.
fn behind(base: String, extra: Option<&String>) -> String {
    let Some(extra) = extra.map(|extra| extra.trim()) else {
        return base;
    };
    let bracketed = BRACKETS
        .iter()
        .any(|(open, close)| extra.starts_with(*open) && extra.ends_with(*close));
    match bracketed {
        true => format!("{base} {extra}"),
        false => format!("{base} ({extra})"),
    }
}

/// The names with their numbers, which the tags list side by side.
fn movements(tags: &Tags) -> Vec<Movement> {
    let number = |of: &[String], at: usize| {
        let told = of.get(at).and_then(|text| text.parse::<u32>().ok());
        told.filter(|n| *n > 0)
    };
    let one = |(at, name): (usize, &String)| Movement {
        name: name.clone(),
        number: number(&tags.movement, at),
        count: number(&tags.movementtotal, at),
    };
    tags.movementname.iter().enumerate().map(one).collect()
}
