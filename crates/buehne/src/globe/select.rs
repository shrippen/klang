//! Which place is at a point of the picture: the light nearest to it, towns before areas.
//! Places behind the earth are never found. `pick` does not serve here: lights are sheets
//! sized in pixels by the shader.

use glam::{Mat4, Vec2, Vec3, vec2};

use super::{Globe, Kind, RADIUS, area_size, way};

/// How squarely a place has to face the eye to be seen: at 0 it is on the rim.
const FACING: f32 = 0.1;

/// `Globe::seen_at` for an eye at `eye` whose view is `matrix`.
fn seen(eye: Vec3, matrix: Mat4, lat: f32, lon: f32) -> Option<Vec2> {
    let out = way(lat, lon);
    if out.dot((eye - out * RADIUS).normalize()) < FACING {
        return None;
    }
    let clip = matrix * (out * RADIUS).extend(1.0);
    (clip.w > 0.0).then(|| vec2(clip.x, -clip.y) / clip.w * 0.5 + 0.5)
}

impl Globe {
    /// Where `lat`, `lon` is in the picture, 0..1 per axis, (0, 0) top left. None behind the
    /// earth.
    pub fn seen_at(&self, lat: f32, lon: f32) -> Option<Vec2> {
        let view = self.view();
        seen(view.at, view.matrix(), lat, lon)
    }

    /// The place at `point` of the picture (0..1 per axis, (0, 0) top left), at most `reach`
    /// pixels of a picture 1080 high off its light; an area is as wide as its ring.
    pub fn place_at(&self, point: Vec2, reach: f32) -> Option<usize> {
        let pixels = self.pixels();
        // Once, not for each of thousands of places.
        let view = self.view();
        let matrix = view.matrix();
        let near = self.places.iter().enumerate().filter_map(|(i, p)| {
            let at = seen(view.at, matrix, p.lat, p.lon)?;
            let far = (at * pixels).distance(point * pixels);
            let most = match p.kind {
                Kind::Town => reach,
                Kind::Area => reach.max(area_size(p.stations, self.eye.height)),
            };
            (far <= most).then_some((p.kind == Kind::Area, far, i))
        });
        near.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(.., i)| i)
    }

    /// The place under the crosshair, as `place_at`.
    pub fn under_cross(&self, reach: f32) -> Option<usize> {
        let eye = self.eye;
        let cross = self.seen_at(eye.lat, eye.lon)?;
        self.place_at(cross, reach)
    }
}
