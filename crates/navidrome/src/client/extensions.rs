//! OpenSubsonic extensions: what a server can do beyond Subsonic.

use serde::Deserialize;

use super::Client;
use crate::error::Error;
use crate::wire;

const SONIC_SIMILARITY: &str = "sonicSimilarity";

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawExtension {
    name: String,
}

impl Client {
    /// Whether the server takes [`Client::sonic_path`]: it lists the extension.
    pub fn finds_sonic_paths(&self) -> Result<bool, Error> {
        self.lists(SONIC_SIMILARITY)
    }

    /// Whether the server lists the extension `name`.
    pub(super) fn lists(&self, name: &str) -> Result<bool, Error> {
        let answer = match self.call("getOpenSubsonicExtensions", &[]) {
            Ok(answer) => answer,
            // A plain Subsonic server does not know the call.
            Err(Error::NotFound | Error::Server { .. }) => return Ok(false),
            Err(why) => return Err(why),
        };
        let listed: Vec<RawExtension> = wire::field(&answer, "openSubsonicExtensions")?;

        Ok(listed.iter().any(|extension| extension.name == name))
    }
}
