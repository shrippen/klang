//! A webcam as the source: a picture, the face in it, how it stands.

mod camera;
mod face;
mod picture;
mod pose;
mod shape;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use camera::Camera;
pub(crate) use camera::names;
use face::Faces;

use crate::{Format, Look, Sensor, Trouble};

/// Who looks through a camera: one tracker at a time. The next waits here for the one before
/// to let its camera go, instead of finding it busy.
static LOOKING: Mutex<()> = Mutex::new(());

pub(crate) struct Webcam {
    camera: Camera,
    faces: Faces,
    toward: [f32; 3],
    /// Declared last: the camera is off before the next one may look.
    _looking: MutexGuard<'static, ()>,
}

/// The camera, then the models: without one they are not loaded, at every try anew.
fn both<C, F>(
    camera: impl FnOnce() -> Result<C, Trouble>,
    models: impl FnOnce() -> Result<F, String>,
) -> Result<(C, F), Trouble> {
    let camera = camera()?;
    Ok((camera, models().map_err(Trouble::Failed)?))
}

impl Webcam {
    pub(crate) fn open(name: Option<&str>) -> Result<Webcam, Trouble> {
        let looking = LOOKING.lock().unwrap_or_else(PoisonError::into_inner);
        let (camera, faces) = both(|| Camera::open(name), Faces::new)?;
        Ok(Webcam {
            camera,
            faces,
            toward: [0.0, 1.0, 0.0],
            _looking: looking,
        })
    }
}

impl Sensor for Webcam {
    fn look(&mut self) -> Result<Look, Trouble> {
        let picture = self.camera.next()?;
        let (width, height) = (picture.width, picture.height);
        let points = self.faces.find(picture).map_err(Trouble::Failed)?;
        let Some(pose) = points.and_then(|points| pose::of(&points, width, height)) else {
            return Ok(Look::Nobody);
        };
        self.toward = pose.toward;
        Ok(Look::Head(pose.turn))
    }

    fn toward(&self) -> [f32; 3] {
        self.toward
    }

    fn name(&self) -> Option<String> {
        Some(self.camera.name().into())
    }

    fn taken(&self) -> Instant {
        self.camera.taken()
    }

    fn sure(&self) -> f32 {
        self.faces.sure()
    }

    fn format(&self) -> Format {
        self.camera.format()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_camera_no_model_is_loaded() {
        let mut loaded = false;
        let opened = both(
            || Err::<(), _>(Trouble::NoCamera),
            || {
                loaded = true;
                Ok(())
            },
        );
        assert_eq!(opened, Err(Trouble::NoCamera));
        assert!(!loaded, "the models were loaded for no camera");
    }
}
