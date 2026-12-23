//! The movements of a classical song. From file tags like a release: what has an odd shape
//! is left out.

use serde::Deserialize;

use super::release::lenient;
use crate::model::Movement;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct RawMovement {
    #[serde(deserialize_with = "lenient")]
    name: String,
    #[serde(deserialize_with = "lenient")]
    number: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    count: Option<u32>,
}

/// Those that say a name or a number.
pub(super) fn movements(raw: Vec<RawMovement>) -> Vec<Movement> {
    raw.into_iter()
        .map(|one| Movement {
            name: one.name,
            // Servers write 0 for what they do not know.
            number: one.number.filter(|n| *n > 0),
            count: one.count.filter(|n| *n > 0),
        })
        .filter(|one| !one.name.is_empty() || one.number.is_some())
        .collect()
}
