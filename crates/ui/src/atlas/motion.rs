//! How the eye goes round the globe: dragged, gliding on, zoomed, flying to a place.
//!
//! ```text
//!  drag ──► eye      glide(v) ──► v decays ──► eye      fly(place) ──► eye eases there
//! ```
//! Drags are in picture heights, speeds in heights a second.

use klang_buehne::globe::{Eye, HIGH, LOW};

/// Radians of the earth from the top of the picture to its bottom, a radius above the ground.
const SPAN: f32 = 0.61;
/// Degrees a drag over the whole height turns at most: high up the ball is small.
const MOST: f32 = 110.0;
const STEEPEST: f32 = 85.0;
/// Towards a pole a degree east is short; no more than this many times a degree north.
const EAST_AT_MOST: f32 = 4.0;
/// A glide keeps 1/e^FRICTION of its speed after a second.
const FRICTION: f32 = 3.0;
/// Heights a second below which a glide has ended.
const STILL: f32 = 0.02;
/// How fast a flight closes in, per second.
const PACE: f32 = 4.0;
/// Degrees and radii within which a flight has arrived.
const THERE: f32 = 0.02;
/// A flight comes down to at least this height.
const NEAR: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum Motion {
    #[default]
    Full,
    /// Nothing moves on its own: no glide, a flight is a jump.
    Reduced,
}

pub(crate) struct Camera {
    eye: Eye,
    glide: [f32; 2],
    goal: Option<Eye>,
    pub(crate) motion: Motion,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Eye {
                lat: 30.0,
                lon: 10.0,
                height: HIGH,
            },
            glide: [0.0; 2],
            goal: None,
            motion: Motion::Full,
        }
    }
}

impl Camera {
    pub(crate) fn eye(&self) -> Eye {
        self.eye
    }

    pub(crate) fn moving(&self) -> bool {
        self.goal.is_some() || self.glide != [0.0; 2]
    }

    pub(crate) fn look(&mut self, eye: Eye) {
        self.halt();
        self.eye = sound(eye);
    }

    /// The ground follows the pointer by `dx`, `dy` picture heights.
    pub(crate) fn drag(&mut self, dx: f32, dy: f32) {
        self.halt();
        self.turn(dx, dy);
    }

    /// Lets go with the pointer's speed.
    pub(crate) fn glide(&mut self, vx: f32, vy: f32) {
        self.halt();
        if self.motion == Motion::Full && vx.is_finite() && vy.is_finite() && vx.hypot(vy) > STILL {
            self.glide = [vx, vy];
        }
    }

    /// Height times `factor`.
    pub(crate) fn zoom(&mut self, factor: f32) {
        self.halt();
        let height = self.eye.height * factor;
        self.eye = sound(Eye { height, ..self.eye });
    }

    pub(crate) fn fly(&mut self, lat: f32, lon: f32) {
        self.halt();
        let height = self.eye.height.min(NEAR);
        let goal = sound(Eye { lat, lon, height });
        if self.motion == Motion::Reduced {
            self.eye = goal;
            return;
        }
        self.goal = Some(goal);
    }

    pub(crate) fn step(&mut self, seconds: f32) {
        if let Some(goal) = self.goal {
            self.close_in(goal, seconds);
            return;
        }
        let [vx, vy] = self.glide;
        let keep = (-FRICTION * seconds).exp();
        // The way of a speed that falls all the while: the same however often one steps.
        let way = (1.0 - keep) / FRICTION;
        self.turn(vx * way, vy * way);
        self.glide = [vx * keep, vy * keep];
        if (vx * keep).hypot(vy * keep) <= STILL {
            self.glide = [0.0; 2];
        }
    }

    fn halt(&mut self) {
        self.glide = [0.0; 2];
        self.goal = None;
    }

    fn turn(&mut self, dx: f32, dy: f32) {
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        let per = (SPAN * self.eye.height).to_degrees().min(MOST);
        let east = per * self.eye.lat.to_radians().cos().recip().min(EAST_AT_MOST);
        self.eye = sound(Eye {
            lat: self.eye.lat + dy * per,
            lon: self.eye.lon - dx * east,
            height: self.eye.height,
        });
    }

    fn close_in(&mut self, goal: Eye, seconds: f32) {
        let share = 1.0 - (-PACE * seconds).exp();
        // The short way round, over the date line where that is nearer.
        let east = wrapped(goal.lon - self.eye.lon);
        let north = goal.lat - self.eye.lat;
        let up = goal.height - self.eye.height;
        if east.abs().max(north.abs()) < THERE && up.abs() < THERE {
            self.eye = goal;
            self.goal = None;
            return;
        }
        self.eye = sound(Eye {
            lat: self.eye.lat + north * share,
            lon: self.eye.lon + east * share,
            height: self.eye.height + up * share,
        });
    }
}

fn wrapped(lon: f32) -> f32 {
    (lon + 180.0).rem_euclid(360.0) - 180.0
}

fn sound(eye: Eye) -> Eye {
    Eye {
        lat: eye.lat.clamp(-STEEPEST, STEEPEST),
        lon: wrapped(eye.lon),
        height: eye.height.clamp(LOW, HIGH),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn over(lat: f32, lon: f32, height: f32) -> Camera {
        let mut camera = Camera::default();
        camera.look(Eye { lat, lon, height });
        camera
    }

    fn settle(camera: &mut Camera) {
        for _ in 0..600 {
            camera.step(FRAME);
        }
        assert!(!camera.moving(), "never comes to rest");
    }

    #[test]
    fn the_ground_follows_the_pointer_and_less_close_up() {
        let mut high = over(0.0, 0.0, 1.0);
        high.drag(0.5, 0.25);
        assert!(high.eye().lon < 0.0 && high.eye().lat > 0.0);
        let mut low = over(0.0, 0.0, 0.1);
        low.drag(0.5, 0.0);
        assert!(low.eye().lon.abs() < high.eye().lon.abs() / 5.0);
    }

    #[test]
    fn the_date_line_and_the_poles_hold() {
        let mut camera = over(84.0, 179.0, 1.0);
        camera.drag(-0.5, 1.0);
        let eye = camera.eye();
        assert!(
            eye.lat <= STEEPEST && (-180.0..=180.0).contains(&eye.lon),
            "{eye:?}"
        );
    }

    #[test]
    fn a_glide_goes_on_and_ends() {
        let mut camera = over(0.0, 0.0, 1.0);
        camera.glide(-1.0, 0.0);
        assert!(camera.moving());
        settle(&mut camera);
        assert!(camera.eye().lon > 5.0, "{}", camera.eye().lon);
    }

    /// Pictures a second are a setting: the eye must not care.
    #[test]
    fn a_glide_goes_as_far_at_thirty_pictures_as_at_a_hundred_and_twenty() {
        let after_a_second = |pictures: u16| {
            let mut camera = over(0.0, 0.0, 1.0);
            camera.glide(-1.0, 0.0);
            for _ in 0..pictures {
                camera.step(f32::from(pictures).recip());
            }
            camera.eye().lon
        };
        let (slow, fast) = (after_a_second(30), after_a_second(120));
        assert!((slow - fast).abs() < fast * 0.005, "{slow} {fast}");
    }

    #[test]
    fn a_drag_stops_a_glide_and_a_flight() {
        let mut camera = over(0.0, 0.0, 1.0);
        camera.glide(-1.0, 0.0);
        camera.drag(0.0, 0.0);
        assert!(!camera.moving());
        camera.fly(50.0, 8.0);
        camera.zoom(0.9);
        assert!(!camera.moving());
    }

    #[test]
    fn zoom_stays_between_low_and_high() {
        let mut camera = over(0.0, 0.0, 1.0);
        camera.zoom(1e6);
        assert_eq!(camera.eye().height, HIGH);
        camera.zoom(0.0);
        assert_eq!(camera.eye().height, LOW);
    }

    #[test]
    fn a_flight_goes_the_short_way_and_arrives() {
        let mut camera = over(0.0, 170.0, 2.0);
        camera.fly(10.0, -170.0);
        camera.step(FRAME);
        assert!(camera.eye().lon > 170.0, "{}", camera.eye().lon);
        settle(&mut camera);
        let eye = camera.eye();
        assert_eq!((eye.lat, eye.lon, eye.height), (10.0, -170.0, NEAR));
    }

    #[test]
    fn with_reduced_motion_nothing_moves_on_its_own() {
        let mut camera = over(0.0, 0.0, 2.0);
        camera.motion = Motion::Reduced;
        camera.glide(1.0, 1.0);
        assert!(!camera.moving());
        camera.fly(10.0, 20.0);
        assert!(!camera.moving());
        assert_eq!((camera.eye().lat, camera.eye().lon), (10.0, 20.0));
    }
}
