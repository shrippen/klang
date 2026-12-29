//! Made-up internet radios of the world (`radios.yaml`): stations that do not exist, at
//! addresses the demo broadcast answers.

use klang_radiobrowser::Record;

const RADIOS: &str = include_str!("radios.yaml");

pub(crate) fn radios() -> Vec<Record> {
    // Shipped with the program and read by a test: it cannot fail.
    serde_norway::from_str(RADIOS).expect("the demo's radios")
}
