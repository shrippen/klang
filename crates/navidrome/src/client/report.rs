//! OpenSubsonic `playbackReport`: what plays, and where in it.

use serde::Deserialize;

use super::{CLIENT_PARAM, Client, MS_PER_S};
use crate::auth;
use crate::error::Error;
use crate::model::{PlayState, Playback};
use crate::wire;

const EXTENSION: &str = "playbackReport";

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawExtension {
    name: String,
}

impl Client {
    /// Whether the server takes [`Client::report_playback`]: it lists the extension.
    pub fn reports_playback(&self) -> Result<bool, Error> {
        let answer = match self.call("getOpenSubsonicExtensions", &[]) {
            Ok(answer) => answer,
            // A plain Subsonic server does not know the call.
            Err(Error::NotFound | Error::Server { .. }) => return Ok(false),
            Err(why) => return Err(why),
        };
        let listed: Vec<RawExtension> = wire::field(&answer, "openSubsonicExtensions")?;

        Ok(listed.iter().any(|extension| extension.name == EXTENSION))
    }

    /// Tells the server where a song of `device` is, for its "now playing" list. It counts
    /// no play for it: that is [`Client::scrobble`]'s.
    pub fn report_playback(&self, playback: &Playback, device: &str) -> Result<(), Error> {
        let state = match playback.state {
            PlayState::Playing => "playing",
            PlayState::Paused => "paused",
            PlayState::Stopped => "stopped",
        };
        let position_ms = (playback.position_s.max(0.0) * MS_PER_S).round() as u64;
        let params = [
            (CLIENT_PARAM, auth::named(device)),
            ("mediaId", playback.id.clone()),
            ("mediaType", "song".to_string()),
            ("positionMs", position_ms.to_string()),
            ("state", state.to_string()),
            ("playbackRate", playback.rate.to_string()),
            ("ignoreScrobble", "true".to_string()),
        ];

        self.call("reportPlayback", &params).map(|_| ())
    }
}
