//! Fixtures without a network: a local server, and records made here.

mod arrange;
mod client;
mod placing;
mod search;

use crate::record::Record;

/// A station that plays, in Germany, without a place.
fn station(id: &str, name: &str) -> Record {
    Record {
        id: id.into(),
        name: name.into(),
        url: format!("https://radio.invalid/{id}"),
        homepage: String::new(),
        country: "DE".into(),
        state: String::new(),
        at: None,
        tags: String::new(),
        codec: "MP3".into(),
        bitrate: 128,
        clicks: 1,
        hls: false,
    }
}

fn at(mut record: Record, lat: f32, lon: f32) -> Record {
    record.at = Some((lat, lon));
    record
}
