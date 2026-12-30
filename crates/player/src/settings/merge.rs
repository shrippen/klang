//! A save keeps what this klang does not know in the file: a later one may have written it.
//!
//! ```text
//!   file  the tree as read          dj-mode: a-later-one   later: 1
//!   read  what klang made of it     dj-mode: discover
//!   now   what klang has to save    dj-mode: discover      notify: false
//!   ───▶  written                   dj-mode: a-later-one   later: 1   notify: false
//! ```
//! Where `now` still is what was `read`, the file's own stands. The person's change is
//! written. A name only the file has stays. The file is not read again for a save: what was
//! edited in it by hand meanwhile is written over.

use std::sync::Arc;

use serde_norway::{Mapping, Value};

use super::Settings;

/// Sections that may hold a secret typed into the file, and its name. It goes to the key
/// store and never back into a file.
const SECRETS: [(&str, &str); 2] = [("navidrome", "password"), ("audiomuse", "token")];

/// The file as it was last read or written.
#[derive(Debug, Clone, Default)]
pub(super) struct Seen(Arc<Trees>);

#[derive(Debug, Default)]
struct Trees {
    /// As it stands in the file, without secrets.
    file: Value,
    /// The settings klang made of it.
    read: Value,
}

/// Two settings are the same whatever file they came from.
impl PartialEq for Seen {
    fn eq(&self, _: &Seen) -> bool {
        true
    }
}

/// `settings` as the tree klang itself would write. By way of the text: a tree made at once
/// would write an `f32` with the digits of an `f64`.
fn tree(settings: &Settings) -> Result<Value, serde_norway::Error> {
    serde_norway::from_str(&serde_norway::to_string(settings)?)
}

impl Seen {
    /// Of the file's `text`, which `settings` were read from.
    pub(super) fn of(text: &str, settings: &Settings) -> Seen {
        let trees = serde_norway::from_str(text).and_then(|file| Ok((file, tree(settings)?)));
        let Ok((mut file, read)) = trees else {
            // E.g. a name twice, which only the typed reader lets pass.
            log::warn!("settings file: a save will not keep what is unknown in it");
            return Seen::default();
        };
        forget_secrets(&mut file);

        Seen(Arc::new(Trees { file, read }))
    }

    /// What to write for `settings`, and what is seen once it is written.
    pub(super) fn merged(&self, settings: &Settings) -> Result<(Value, Seen), serde_norway::Error> {
        let now = tree(settings)?;
        let file = merge(&self.0.file, &self.0.read, &now);
        let seen = Seen(Arc::new(Trees {
            file: file.clone(),
            read: now,
        }));

        Ok((file, seen))
    }
}

fn merge(file: &Value, read: &Value, now: &Value) -> Value {
    match (file, now) {
        (Value::Mapping(file), Value::Mapping(now)) => Value::Mapping(entries(file, read, now)),
        _ if read == now => file.clone(),
        (Value::Sequence(file), Value::Sequence(now)) => Value::Sequence(items(file, read, now)),
        _ => now.clone(),
    }
}

/// In the file's order, what is new behind. A name that was read and is gone now was taken
/// out, e.g. a haptic device; one never read is unknown and stays.
fn entries(file: &Mapping, read: &Value, now: &Mapping) -> Mapping {
    let mut merged = Mapping::new();
    for (key, old) in file {
        match (now.get(key), read.get(key)) {
            (Some(new), was) => {
                let was = was.unwrap_or(&Value::Null);
                merged.insert(key.clone(), merge(old, was, new));
            }
            (None, None) => {
                merged.insert(key.clone(), old.clone());
            }
            (None, Some(_)) => {}
        }
    }
    for (key, new) in now {
        if !merged.contains_key(key) {
            merged.insert(key.clone(), new.clone());
        }
    }

    merged
}

/// The equalizer's bands, which have no names. An unchanged band is found wherever it moved
/// and brings what the file says of it. A changed one is the one at its place, as long as
/// none came or went; else it is new.
fn items(file: &[Value], read: &Value, now: &[Value]) -> Vec<Value> {
    let read = read.as_sequence().map(Vec::as_slice).unwrap_or_default();
    let item = |(at, new): (usize, &Value)| {
        let same = |index: &usize| read.get(*index) == Some(new);
        let found = Some(at)
            .filter(same)
            .or_else(|| (0..read.len()).find(same))
            .or_else(|| (read.len() == now.len()).then_some(at));
        match found.and_then(|index| Some((file.get(index)?, read.get(index)?))) {
            Some((old, was)) => merge(old, was, new),
            None => new.clone(),
        }
    };

    now.iter().enumerate().map(item).collect()
}

fn untagged(value: &Value) -> &Value {
    match value {
        Value::Tagged(tagged) => untagged(&tagged.value),
        value => value,
    }
}

/// Takes the secrets out of `file`; a tag does not hide one from the reader, so not here.
fn forget_secrets(file: &mut Value) {
    for (section, secret) in SECRETS {
        let Some(found) = file.get_mut(section) else {
            continue;
        };
        let Value::Mapping(entries) = untagged(found) else {
            continue;
        };
        let entries = entries.iter();
        let others = entries.filter(|(key, _)| untagged(key).as_str() != Some(secret));
        *found = Value::Mapping(others.map(|(k, v)| (k.clone(), v.clone())).collect());
    }
}
