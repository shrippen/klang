//! A webcam as the source: a picture, the face in it, how it stands.

mod camera;
mod face;
mod picture;
mod pose;
mod shape;

use std::sync::{Mutex, MutexGuard, PoisonError};

use camera::Camera;
pub(crate) use camera::names;
use face::Faces;

use crate::{Look, Sensor, Trouble};

/// Who looks through a camera: one tracker at a time. The next waits here for the one before
/// to let its camera go, instead of finding it busy.
static LOOKING: Mutex<()> = Mutex::new(());

pub(crate) struct Webcam {
    camera: Camera,
    faces: Faces,
    /// Declared last: the camera is off before the next one may look.
    _looking: MutexGuard<'static, ()>,
}

impl Webcam {
    pub(crate) fn open(name: Option<&str>) -> Result<Webcam, Trouble> {
        // The models first: the camera is on only while it is looked through.
        let faces = Faces::new().map_err(Trouble::Failed)?;
        let looking = LOOKING.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Webcam {
            camera: Camera::open(name)?,
            faces,
            _looking: looking,
        })
    }
}

impl Sensor for Webcam {
    fn look(&mut self) -> Result<Look, Trouble> {
        let picture = self.camera.next()?;
        let (width, height) = (picture.width, picture.height);
        let points = self.faces.find(picture).map_err(Trouble::Failed)?;
        let turn = points.and_then(|points| pose::turn(&points, width, height));
        Ok(turn.map_or(Look::Nobody, Look::Head))
    }
}
