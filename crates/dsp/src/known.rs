//! Words a later klang may write: what a file says and this one does not know.

use serde::Deserialize;
use serde::de::IgnoredAny;

/// A value this klang does not know (a later one's, a typo) reads as the default, so it
/// never keeps the file from being read. For `#[serde(deserialize_with = "…")]`; not for
/// an enum written with a YAML tag (`!fixed 8`).
pub fn known<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value<T> {
        Known(T),
        Other(IgnoredAny),
    }

    Ok(match Value::deserialize(from)? {
        Value::Known(value) => value,
        Value::Other(_) => T::default(),
    })
}
