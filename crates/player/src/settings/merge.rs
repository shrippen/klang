//! A save keeps what this klang does not know in the file: a later one may have written it.
//!
//! ```text
//!   load   dj-mode: a-later-one   later: 1   ───▶  extras: (dj-mode, word), (later, 1)
//!   save   klang's own settings + the extras that still fit
//! ```
//! An extra is a name klang does not know, or a word where it read another one (or none);
//! a word stands only while the setting still is what was read. Not kept: tags on names and names
//! that are no text, numbers beyond 64 bits (they, and a name twice, lose all extras),
//! what is unknown in a changed equalizer band, and anything that may hold a secret. The
//! file is not read again for a save: what was edited in it by hand meanwhile is written
//! over.

use std::fmt;
use std::sync::Arc;

use klang_dsp::quietly;
use serde_norway::Value;

use super::Settings;

/// Names that hold a secret; it goes to the key store and never back into a file.
const SECRET_NAMES: [&str; 2] = ["password", "token"];
/// Names klang keeps elsewhere (`file.rs`): not a later klang's, so not kept.
pub(super) const MOVED_NAMES: [&str; 2] = ["eq-device", "eq-left"];
/// YAML's "take the entries of that one too": what it brings cannot be told from a name.
const MERGE_NAME: &str = "<<";

/// One step to a place in the settings.
#[derive(Clone)]
enum Step {
    Name(String),
    /// The band that reads so. Bands have no names.
    Band(Value),
}

impl Step {
    /// The same place in `now` and in its copy `whole`.
    fn down<'a, 'b>(
        &self,
        now: &'a Value,
        whole: &'b mut Value,
    ) -> Option<(&'a Value, &'b mut Value)> {
        match self {
            Step::Name(name) => Some((now.get(name.as_str())?, whole.get_mut(name.as_str())?)),
            Step::Band(was) => {
                let bands = now.as_sequence()?;
                let at = only(bands, was)?;
                Some((&bands[at], whole.as_sequence_mut()?.get_mut(at)?))
            }
        }
    }
}

/// One thing of the file that klang itself would not write.
#[derive(Clone)]
struct Extra {
    path: Vec<Step>,
    value: Value,
    /// What klang read in place of the word; none for a name it does not know.
    was: Option<Value>,
}

/// What a save adds to klang's own settings, from the file as last read or written.
#[derive(Clone, Default)]
pub(super) struct Seen(Arc<Vec<Extra>>);

/// Two settings are the same whatever file they came from.
impl PartialEq for Seen {
    fn eq(&self, _: &Seen) -> bool {
        true
    }
}

/// Never the values: they are the person's.
impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Seen({} extras)", self.0.len())
    }
}

/// `settings` as the tree klang itself would write. By way of the text: a tree made at once
/// would write an `f32` with the digits of an `f64`.
fn tree(settings: &Settings) -> Result<Value, serde_norway::Error> {
    serde_norway::from_str(&serde_norway::to_string(settings)?)
}

impl Seen {
    /// Of the file's `text`, which `settings` were read from, secrets typed into it still
    /// in them.
    pub(super) fn of(text: &str, settings: &Settings) -> Seen {
        let trees = serde_norway::from_str(text).and_then(|file| Ok((file, tree(settings)?)));
        let Ok((file, read)) = trees else {
            log::warn!("settings file: a save will not keep what is unknown in it");
            return Seen::default();
        };
        let mut extras = Vec::new();
        collect(&file, &read, &[], &mut extras);

        // A secret may stand elsewhere too, by an alias; unquoted digits are a number.
        let secrets = [&settings.navidrome.password, &settings.audiomuse.token];
        let secrets: Vec<Value> = secrets
            .into_iter()
            .filter(|secret| !secret.is_empty())
            .flat_map(|secret| {
                let scalar = serde_norway::from_str(secret).ok();
                [Some(Value::String(secret.clone())), scalar]
            })
            .flatten()
            .collect();
        extras.retain(|extra| !extra.moved() && extra.safe(&secrets));

        Seen(Arc::new(extras))
    }

    /// The text to write for `settings`, and what is seen once it is written.
    pub(super) fn written(
        &self,
        settings: &Settings,
    ) -> Result<(String, Seen), serde_norway::Error> {
        let own = serde_norway::to_string(settings)?;
        if self.0.is_empty() {
            return Ok((own, Seen::default()));
        }
        let now: Value = serde_norway::from_str(&own)?;
        let mut whole = now.clone();
        let fitting = self.0.iter();
        let fitting = fitting.filter(|extra| extra.put(&now, &mut whole).is_some());
        let kept: Vec<Extra> = fitting.cloned().collect();

        // Whatever was added, klang has to read its own settings out of the text.
        match serde_norway::to_string(&whole) {
            Ok(text) if reads_as(&text, &now) => Ok((text, Seen(Arc::new(kept)))),
            _ => {
                log::warn!("settings file: saved without what is unknown in it");
                Ok((own, Seen::default()))
            }
        }
    }
}

fn reads_as(text: &str, now: &Value) -> bool {
    let read = quietly(|| serde_norway::from_str::<Settings>(text));
    let read = read.and_then(|read| tree(&read));
    read.is_ok_and(|read| read == *now)
}

/// What `file` says that `read`, klang's own tree of it, does not.
fn collect(file: &Value, read: &Value, path: &[Step], found: &mut Vec<Extra>) {
    match (file, read) {
        (Value::Mapping(file), Value::Mapping(read)) => {
            for (name, value) in file {
                let Value::String(name) = name else {
                    continue;
                };
                let path = with(path, Step::Name(name.clone()));
                match read.get(name.as_str()) {
                    Some(was) => collect(value, was, &path, found),
                    None => found.push(Extra {
                        path,
                        value: value.clone(),
                        was: None,
                    }),
                }
            }
        }
        (Value::Sequence(file), Value::Sequence(bands)) if file.len() == bands.len() => {
            for (value, was) in file.iter().zip(bands) {
                if only(bands, was).is_some() {
                    collect(value, was, &with(path, Step::Band(was.clone())), found);
                }
            }
        }
        // Read as nothing: a choice that may be left open, like what a device follows.
        (Value::String(_), Value::String(_) | Value::Null) if file != read => {
            found.push(Extra {
                path: path.to_vec(),
                value: file.clone(),
                was: Some(read.clone()),
            });
        }
        _ => {}
    }
}

fn with(path: &[Step], step: Step) -> Vec<Step> {
    let mut path = path.to_vec();
    path.push(step);
    path
}

/// Where the one item equal to `wanted` stands.
fn only(items: &[Value], wanted: &Value) -> Option<usize> {
    let mut at = items.iter().enumerate().filter(|(_, item)| *item == wanted);
    let first = at.next()?.0;
    at.next().is_none().then_some(first)
}

fn is_secret_name(name: &str) -> bool {
    name == MERGE_NAME
        || SECRET_NAMES
            .iter()
            .any(|secret| name.eq_ignore_ascii_case(secret))
}

/// No secret in `value` or below it, by name or by content, and only names that are text.
fn harmless(value: &Value, secrets: &[Value]) -> bool {
    match value {
        _ if secrets.contains(value) => false,
        Value::Sequence(items) => items.iter().all(|item| harmless(item, secrets)),
        Value::Tagged(tagged) => harmless(&tagged.value, secrets),
        Value::Mapping(entries) => entries.iter().all(|(name, value)| match name {
            Value::String(text) => {
                !is_secret_name(text) && !secrets.contains(name) && harmless(value, secrets)
            }
            _ => false,
        }),
        _ => true,
    }
}

impl Extra {
    fn moved(&self) -> bool {
        matches!(&self.path[..], [Step::Name(name)] if MOVED_NAMES.contains(&name.as_str()))
    }

    fn safe(&self, secrets: &[Value]) -> bool {
        let named = self.path.iter().all(|step| match step {
            Step::Name(name) => {
                !is_secret_name(name) && !secrets.contains(&Value::String(name.clone()))
            }
            Step::Band(_) => true,
        });
        named && harmless(&self.value, secrets)
    }

    /// Into `whole`, a copy of `now`, where it still fits. Bands are found in `now`, which
    /// no extra has changed.
    fn put(&self, now: &Value, whole: &mut Value) -> Option<()> {
        let (Step::Name(last), parents) = self.path.split_last()? else {
            return None;
        };
        let (now, whole) = parents
            .iter()
            .try_fold((now, whole), |(now, whole), step| step.down(now, whole))?;

        let entries = whole.as_mapping_mut()?;
        let name = Value::String(last.clone());
        match &self.was {
            Some(was) if now.get(last.as_str()) != Some(was) => return None,
            None if entries.contains_key(&name) => return None,
            _ => {}
        }
        entries.insert(name, self.value.clone());
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Should something be collected that klang cannot read back, the save drops it.
    #[test]
    fn what_would_spoil_the_file_is_not_written() {
        let spoiling = Extra {
            path: vec![Step::Name("notify".into())],
            value: Value::String("perhaps".into()),
            was: Some(Value::Bool(true)),
        };
        let seen = Seen(Arc::new(vec![spoiling]));
        let settings = Settings::default();

        let (text, after) = seen.written(&settings).unwrap();

        assert_eq!(text, serde_norway::to_string(&settings).unwrap());
        assert!(after.0.is_empty());
    }
}
