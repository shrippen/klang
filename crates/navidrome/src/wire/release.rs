//! What an album says about itself as a release, and its notes. The values come from file
//! tags: whatever has an odd shape is left out, never failing the album.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::model::{DiscTitle, Release};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawRelease {
    #[serde(deserialize_with = "lenient")]
    version: String,
    #[serde(deserialize_with = "each")]
    release_types: Vec<String>,
    #[serde(deserialize_with = "each")]
    record_labels: Vec<RawName>,
    #[serde(deserialize_with = "lenient")]
    original_release_date: RawDate,
    #[serde(deserialize_with = "lenient")]
    release_date: RawDate,
    #[serde(deserialize_with = "each")]
    disc_titles: Vec<RawDisc>,
    #[serde(deserialize_with = "each")]
    genres: Vec<RawName>,
    #[serde(deserialize_with = "each")]
    moods: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    is_compilation: bool,
}

/// Month and day may come too; klang shows the year.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RawDate {
    year: Option<u32>,
}

#[derive(Deserialize)]
pub(super) struct RawName {
    name: String,
}

#[derive(Deserialize)]
struct RawDisc {
    disc: u32,
    title: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawAlbumInfo {
    #[serde(deserialize_with = "lenient")]
    pub(crate) notes: String,
}

/// `T`, or its default for a value that is no `T`.
pub(super) fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(
    from: D,
) -> Result<T, D::Error> {
    let value = Value::deserialize(from)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// The entries of a list that read as `T`; none if it is no list.
pub(super) fn each<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> Result<Vec<T>, D::Error> {
    let Value::Array(entries) = Value::deserialize(from)? else {
        return Ok(Vec::new());
    };

    Ok(entries
        .into_iter()
        .filter_map(|entry| T::deserialize(entry).ok())
        .collect())
}

fn filled(texts: impl IntoIterator<Item = String>) -> Vec<String> {
    texts.into_iter().filter(|text| !text.is_empty()).collect()
}

pub(super) fn names(entries: Vec<RawName>) -> Vec<String> {
    filled(entries.into_iter().map(|entry| entry.name))
}

impl From<RawRelease> for Release {
    fn from(raw: RawRelease) -> Self {
        let discs = raw.disc_titles.into_iter();
        let discs = discs.filter(|disc| !disc.title.is_empty());

        Release {
            version: raw.version,
            types: filled(raw.release_types),
            labels: names(raw.record_labels),
            // Servers write 0 for an unknown year.
            original_year: raw.original_release_date.year.filter(|year| *year > 0),
            year: raw.release_date.year.filter(|year| *year > 0),
            disc_titles: discs
                .map(|disc| DiscTitle {
                    disc: disc.disc,
                    title: disc.title,
                })
                .collect(),
            genres: names(raw.genres),
            moods: filled(raw.moods),
            compilation: raw.is_compilation,
        }
    }
}
