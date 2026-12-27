//! Subsonic token authentication: `t = md5(password + salt)`.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use md5::{Digest, Md5};

const API_VERSION: &str = "1.16.1";
const CLIENT_NAME: &str = "klang";

pub(crate) fn token(password: &str, salt: &str) -> String {
    let mut hash = Md5::new();
    hash.update(password.as_bytes());
    hash.update(salt.as_bytes());

    hex::encode(hash.finalize())
}

/// A fresh salt per request. It only has to differ between requests, so the
/// randomly keyed std hasher is enough; no random-number crate needed.
pub(crate) fn salt() -> String {
    let word = || RandomState::new().build_hasher().finish();

    format!("{:016x}{:016x}", word(), word())
}

/// klang on one machine, e.g. "klang (geralt)".
pub(crate) fn named(device: &str) -> String {
    format!("{CLIENT_NAME} ({device})")
}

/// The parameters every request starts with.
pub(crate) fn params(user: &str, password: &str, salt: &str) -> Vec<(String, String)> {
    let pair = |key: &str, value: &str| (key.to_string(), value.to_string());

    vec![
        pair("u", user),
        pair("t", &token(password, salt)),
        pair("s", salt),
        pair("v", API_VERSION),
        pair("c", CLIENT_NAME),
        pair("f", "json"),
    ]
}
