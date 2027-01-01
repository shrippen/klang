//! Words a later klang may write: what a file says and this one does not know. Such a value
//! reads as the default, in whatever shape it comes, so it never keeps the file from being
//! read.

use std::cell::Cell;
use std::fmt;

use serde::de::value::{Error as WordError, StrDeserializer};
use serde::de::{EnumAccess, IgnoredAny, MapAccess, SeqAccess, VariantAccess, Visitor};
use serde::{Deserialize, Deserializer};

/// What stands where a choice is expected, in any shape a file can have. A derived or
/// untagged reader cannot take a YAML tag (`!every 3`); this one can.
#[derive(Debug, Clone, PartialEq)]
pub enum Loose {
    Text(String),
    Whole(u64),
    /// The entries whose key is a word.
    Map(Vec<(String, Loose)>),
    /// A YAML tag, without its `!`, and what it holds.
    Tagged(String, Box<Loose>),
    Null,
    Other,
}

impl<'de> Deserialize<'de> for Loose {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Loose, D::Error> {
        from.deserialize_any(AnyShape)
    }
}

struct AnyShape;

impl<'de> Visitor<'de> for AnyShape {
    type Value = Loose;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_str<E>(self, text: &str) -> Result<Loose, E> {
        Ok(Loose::Text(text.to_string()))
    }

    fn visit_u64<E>(self, number: u64) -> Result<Loose, E> {
        Ok(Loose::Whole(number))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Loose, E> {
        Ok(Loose::Other)
    }

    // Beyond 64 bits.
    fn visit_u128<E>(self, _: u128) -> Result<Loose, E> {
        Ok(Loose::Other)
    }

    fn visit_i128<E>(self, _: i128) -> Result<Loose, E> {
        Ok(Loose::Other)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Loose, E> {
        Ok(Loose::Other)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Loose, E> {
        Ok(Loose::Other)
    }

    fn visit_unit<E>(self) -> Result<Loose, E> {
        Ok(Loose::Null)
    }

    fn visit_none<E>(self) -> Result<Loose, E> {
        Ok(Loose::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Loose, A::Error> {
        while list.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Loose::Other)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Loose, A::Error> {
        let mut entries = Vec::new();
        while let Some((key, value)) = map.next_entry::<Loose, Loose>()? {
            if let Loose::Text(key) = key {
                entries.push((key, value));
            }
        }
        Ok(Loose::Map(entries))
    }

    fn visit_enum<A: EnumAccess<'de>>(self, tagged: A) -> Result<Loose, A::Error> {
        let (tag, value) = tagged.variant::<String>()?;
        Ok(Loose::Tagged(tag, Box::new(value.newtype_variant()?)))
    }
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// Runs `read`, which reads again what was read before: nothing is said of what is left
/// aside, it was said then.
pub fn quietly<T>(read: impl FnOnce() -> T) -> T {
    QUIET.set(true);
    let out = read();
    QUIET.set(false);
    out
}

/// Says that a value was not taken; never which one, it may be private.
pub fn left_aside() {
    if QUIET.get() {
        return;
    }
    log::warn!("unknown value for a setting or a queue: left aside");
}

fn word<'de, T: Deserialize<'de>>(text: &str) -> Option<T> {
    T::deserialize(StrDeserializer::<WordError>::new(text)).ok()
}

/// A choice written as a word; anything else reads as the default. For
/// `#[serde(deserialize_with = "…")]`.
pub fn known<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    let value = match Loose::deserialize(from)? {
        Loose::Text(text) => word(&text),
        _ => None,
    };

    Ok(value.unwrap_or_else(|| {
        left_aside();
        T::default()
    }))
}

/// `known` for a choice that may be left open (`~`).
pub fn known_some<'de, D, T>(from: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let value = match Loose::deserialize(from)? {
        Loose::Null => return Ok(None),
        Loose::Text(text) => word(&text),
        _ => None,
    };
    if value.is_none() {
        left_aside();
    }

    Ok(value)
}
