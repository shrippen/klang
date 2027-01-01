//! What `settings.yaml` keeps of the head tracking.

use std::collections::BTreeMap;

use klang_dsp::known_some;
use serde::{Deserialize, Serialize};

/// On headphones the music stays where it is while the head turns.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "HeadWritten")]
pub struct HeadTracking {
    /// Off until the person says yes: it may switch a camera on.
    pub follow: bool,
    pub source: klang_head::Source,
    /// The name of the camera to look through; none is the first there is, whose name is
    /// put here once it works.
    pub camera: Option<String>,
    /// The middle set for a camera, by its name; without one it is where the head looks first.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub middles: BTreeMap<String, Middle>,
}

/// Where the listener's middle is for one camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Middle {
    /// The head looking there, in the camera's frame: a quaternion [w, x, y, z].
    pub front: [f32; 4],
    /// Where the camera stands from that middle, in degrees: to the right, and up.
    pub yaw: f32,
    pub pitch: f32,
}

/// [`HeadTracking`] as the file has it; `source` is none for one klang does not know.
#[derive(Deserialize)]
#[serde(default)]
struct HeadWritten {
    follow: bool,
    #[serde(deserialize_with = "known_some")]
    source: Option<klang_head::Source>,
    camera: Option<String>,
    middles: BTreeMap<String, Middle>,
}

impl Default for HeadWritten {
    fn default() -> Self {
        HeadWritten {
            follow: false,
            source: Some(klang_head::Source::default()),
            camera: None,
            middles: BTreeMap::new(),
        }
    }
}

impl From<HeadWritten> for HeadTracking {
    /// The yes was to a source: for one klang does not know it follows nothing, rather
    /// than switch on a camera nobody agreed to.
    fn from(written: HeadWritten) -> Self {
        HeadTracking {
            follow: written.follow && written.source.is_some(),
            source: written.source.unwrap_or_default(),
            camera: written.camera,
            middles: written.middles,
        }
    }
}
