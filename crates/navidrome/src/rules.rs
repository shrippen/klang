//! The rules of a smart playlist, as far as klang can edit them, and Navidrome's JSON of them.
//!
//! ```text
//!  Rules { all, conditions, sort, order, limit }
//!    ⇅
//!  {"all":[{"gt":{"year":1989}}, …], "sort":"title", "order":"asc", "limit":50}
//! ```
//! Each field and operator here was tried against Navidrome 0.64.2: the server takes an
//! unknown one without a word and the playlist stays empty. Rules that hold anything else
//! (nested groups, other fields, `.nsp` extras) are not understood and never written.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};

/// Stars a song can have.
const MOST_STARS: u32 = 5;
/// The largest number the editor's fields hold (Qt's `int`).
const MOST: u32 = i32::MAX as u32;
/// Songs without a year have 0 in Navidrome.
const FIRST_YEAR: u32 = 1;
const ALL: &str = "all";
const ANY: &str = "any";
const SORT: &str = "sort";
const ORDER: &str = "order";
const LIMIT: &str = "limit";

/// Whether every condition must hold, or one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    #[default]
    All,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    Genre,
    Year,
    Artist,
    Album,
    Title,
    /// A heart.
    Loved,
    Stars,
    LastPlayed,
    PlayCount,
    /// Added to the library.
    Added,
    Bpm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Op {
    Is,
    IsNot,
    Contains,
    /// From `value` to `to`, both included.
    Range,
    /// `value` or more.
    AtLeast,
    /// `value` or less.
    AtMost,
    MoreThan,
    LessThan,
    /// In the last `value` days.
    InTheLast,
    NotInTheLast,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Number(u32),
    Text(String),
}

/// Example: `{"field":"year","op":"range","value":1990,"to":1999}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub field: Field,
    pub op: Op,
    pub value: Value,
    /// The end of a `Range`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    #[default]
    Title,
    Artist,
    Album,
    Year,
    Random,
    PlayCount,
    LastPlayed,
    Added,
    Stars,
    Bpm,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    #[default]
    Asc,
    Desc,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    #[serde(rename = "match", default)]
    pub all: Match,
    pub conditions: Vec<Condition>,
    #[serde(default)]
    pub sort: Sort,
    #[serde(default)]
    pub order: Order,
    /// Most songs it holds; none: all that match.
    #[serde(default)]
    pub limit: Option<u32>,
}

/// The name Navidrome has for a field.
const FIELDS: [(Field, &str); 11] = [
    (Field::Genre, "genre"),
    (Field::Year, "year"),
    (Field::Artist, "artist"),
    (Field::Album, "album"),
    (Field::Title, "title"),
    (Field::Loved, "loved"),
    (Field::Stars, "rating"),
    (Field::LastPlayed, "lastplayed"),
    (Field::PlayCount, "playcount"),
    (Field::Added, "dateadded"),
    (Field::Bpm, "bpm"),
];

const SORTS: [(Sort, &str); 10] = [
    (Sort::Title, "title"),
    (Sort::Artist, "artist"),
    (Sort::Album, "album"),
    (Sort::Year, "year"),
    (Sort::Random, "random"),
    (Sort::PlayCount, "playcount"),
    (Sort::LastPlayed, "lastplayed"),
    (Sort::Added, "dateadded"),
    (Sort::Stars, "rating"),
    (Sort::Bpm, "bpm"),
];

impl Field {
    fn native(self) -> &'static str {
        let named = FIELDS.iter().find(|(field, _)| *field == self);
        named.map_or("", |(_, name)| name)
    }

    /// The operators klang offers for it. Of `AtLeast` and `MoreThan` (both Navidrome's
    /// `gt`) a field has at most one, as of `AtMost` and `LessThan`.
    fn ops(self) -> &'static [Op] {
        match self {
            Field::Genre => &[Op::Is, Op::IsNot],
            Field::Year | Field::Bpm => &[Op::Range, Op::AtLeast, Op::AtMost],
            Field::Artist | Field::Album => &[Op::Contains, Op::Is],
            Field::Title => &[Op::Contains],
            Field::Loved => &[Op::Is],
            Field::Stars => &[Op::AtLeast],
            Field::LastPlayed => &[Op::InTheLast, Op::NotInTheLast],
            Field::PlayCount => &[Op::MoreThan, Op::LessThan],
            Field::Added => &[Op::InTheLast],
        }
    }
}

impl Op {
    fn native(self) -> &'static str {
        match self {
            Op::Is => "is",
            Op::IsNot => "isNot",
            Op::Contains => "contains",
            Op::Range => "inTheRange",
            Op::AtLeast | Op::MoreThan => "gt",
            Op::AtMost | Op::LessThan => "lt",
            Op::InTheLast => "inTheLast",
            Op::NotInTheLast => "notInTheLast",
        }
    }
}

impl Condition {
    /// Whether the field has the operator and the value is one it can take.
    fn complete(&self) -> bool {
        if !self.field.ops().contains(&self.op) || (self.to.is_some() != (self.op == Op::Range)) {
            return false;
        }

        match (&self.value, self.field) {
            (Value::Flag(_), field) => field == Field::Loved,
            (Value::Text(text), Field::Genre | Field::Artist | Field::Album | Field::Title) => {
                !text.trim().is_empty()
            }
            (Value::Number(value), _) => self.number_fits(*value),
            (Value::Text(_), _) => false,
        }
    }

    fn number_fits(&self, value: u32) -> bool {
        if value.max(self.to.unwrap_or_default()) > MOST {
            return false;
        }

        match self.field {
            Field::Year | Field::Bpm => value >= 1 && self.to.is_none_or(|to| to >= value),
            Field::Stars => (1..=MOST_STARS).contains(&value),
            Field::LastPlayed | Field::Added => value >= 1,
            // "Heard less than 0 times" holds nothing.
            Field::PlayCount => self.op != Op::LessThan || value >= 1,
            Field::Genre | Field::Artist | Field::Album | Field::Title | Field::Loved => false,
        }
    }

    /// `{"<op>": {"<field>": value}}`.
    fn to_native(&self) -> Json {
        // "Less than 1991" would take the songs without a year too.
        if let (Field::Year, Op::AtMost, Value::Number(to)) = (self.field, self.op, &self.value) {
            return json!({Op::Range.native(): {Field::Year.native(): [FIRST_YEAR, to]}});
        }

        let value = match (&self.value, self.op) {
            (Value::Number(from), Op::Range) => json!([from, self.to]),
            // Navidrome has no "or more": one below, and more than that.
            (Value::Number(value), Op::AtLeast) => json!(value - 1),
            (Value::Number(value), Op::AtMost) => json!(value.saturating_add(1)),
            (value, _) => json!(value),
        };
        let of = Map::from_iter([(self.field.native().to_string(), value)]);

        Json::Object(Map::from_iter([(
            self.op.native().to_string(),
            Json::Object(of),
        )]))
    }

    fn from_native(native: &Json) -> Option<Condition> {
        let (op_name, of) = only(native)?;
        let (field_name, value) = only(of)?;
        let field = FIELDS.iter().find(|(_, name)| *name == field_name)?.0;
        let op = *field.ops().iter().find(|op| op.native() == op_name)?;

        let (value, to) = match op {
            // It takes songs without a year, which no condition here says.
            Op::AtMost if field == Field::Year => return None,
            Op::Range => {
                let [from, to]: [u32; 2] = serde_json::from_value(value.clone()).ok()?;
                (Value::Number(from), Some(to))
            }
            _ => (serde_json::from_value(value.clone()).ok()?, None),
        };
        let value = match (op, value) {
            (Op::AtLeast, Value::Number(more)) => Value::Number(more.checked_add(1)?),
            (Op::AtMost, Value::Number(less)) => Value::Number(less.checked_sub(1)?),
            (_, value) => value,
        };
        let (op, value, to) = match (field, op, value, to) {
            (Field::Year, Op::Range, Value::Number(FIRST_YEAR), Some(to)) => {
                (Op::AtMost, Value::Number(to), None)
            }
            (_, op, value, to) => (op, value, to),
        };
        let condition = Condition {
            field,
            op,
            value,
            to,
        };

        condition.complete().then_some(condition)
    }
}

/// The one entry of an object with exactly one.
fn only(object: &Json) -> Option<(&str, &Json)> {
    let object = object.as_object().filter(|object| object.len() == 1)?;

    object
        .iter()
        .next()
        .map(|(key, value)| (key.as_str(), value))
}

impl Rules {
    /// Navidrome's JSON; none while a condition is incomplete or there is none.
    pub(crate) fn to_native(&self) -> Option<Json> {
        let complete = !self.conditions.is_empty()
            && self.conditions.iter().all(Condition::complete)
            && self.limit.is_none_or(|limit| (1..=MOST).contains(&limit));
        if !complete {
            return None;
        }

        let group = match self.all {
            Match::All => ALL,
            Match::Any => ANY,
        };
        let conditions = self.conditions.iter().map(Condition::to_native).collect();
        let sort = SORTS.iter().find(|(sort, _)| *sort == self.sort)?.1;
        let mut native = Map::from_iter([
            (group.to_string(), Json::Array(conditions)),
            (SORT.to_string(), json!(sort)),
            (ORDER.to_string(), json!(self.order)),
        ]);
        if let Some(limit) = self.limit {
            native.insert(LIMIT.to_string(), json!(limit));
        }

        Some(Json::Object(native))
    }

    /// The rules of Navidrome's JSON; none if klang cannot express all of them.
    pub(crate) fn from_native(native: &Json) -> Option<Rules> {
        let native = native.as_object()?;
        let known = [ALL, ANY, SORT, ORDER, LIMIT];
        if native.keys().any(|key| !known.contains(&key.as_str())) {
            return None;
        }
        let (all, group) = match (native.get(ALL), native.get(ANY)) {
            (Some(group), None) => (Match::All, group),
            (None, Some(group)) => (Match::Any, group),
            _ => return None,
        };
        let conditions: Option<Vec<Condition>> = group
            .as_array()?
            .iter()
            .map(Condition::from_native)
            .collect();

        let sort = match native.get(SORT) {
            Some(name) => {
                SORTS
                    .iter()
                    .find(|(_, known)| name.as_str() == Some(known))?
                    .0
            }
            None => Sort::default(),
        };
        let order = match native.get(ORDER) {
            Some(order) => serde_json::from_value(order.clone()).ok()?,
            None => Order::default(),
        };
        let limit = match native.get(LIMIT) {
            Some(limit) => Some(serde_json::from_value(limit.clone()).ok()?),
            None => None,
        };
        let rules = Rules {
            all,
            conditions: conditions?,
            sort,
            order,
            limit,
        };

        rules.to_native().is_some().then_some(rules)
    }
}

#[cfg(test)]
mod tests;
