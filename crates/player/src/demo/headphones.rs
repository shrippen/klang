//! Made-up headphones in the form of OPRA's file: the client's fixture.

use klang_opra::{Headphone, parse};

const LIST: &str = include_str!("../../../opra/fixtures/database_v1.jsonl");

pub(crate) fn headphones() -> Vec<Headphone> {
    // Reading from memory cannot fail.
    parse(LIST.as_bytes()).unwrap_or_default()
}
