//! Rays against what the lens shows, and against trying every triangle.

use glam::{Mat4, Quat, vec2, vec3};

use super::*;
use crate::mesh::{ball, block, boulder, hash, tube};
use crate::props::Thing;
use crate::tree::tried;
use crate::view::{Lens, View};

const BOX: u32 = 1;
const WALL: u32 = 2;

fn thing(at: Vec3, size: Vec3, turn: Quat) -> Thing {
    Thing::new(
        Affine3A::from_scale_rotation_translation(size, turn, at),
        Vec3::ONE,
    )
}

fn cube(at: Vec3) -> Thing {
    thing(at, Vec3::ONE, Quat::IDENTITY)
}

fn picker(things: Vec<Thing>) -> Picker {
    let mut props = Props::default();
    props.add(BOX, Layer::Solid, block(0.0), things);
    Picker::new(&props)
}

/// Cubes on the -z axis' side, a wall two metres wide between them and the eye's right.
fn walled(things: Vec<Thing>) -> Picker {
    let mut props = Props::default();
    props.add(BOX, Layer::Solid, block(0.0), things);
    let wall = thing(vec3(1.0, 0.0, -3.0), vec3(2.0, 4.0, 0.1), Quat::IDENTITY);
    props.add(WALL, Layer::Solid, block(0.0), vec![wall]);
    Picker::new(&props)
}

fn all(_: u32) -> Role {
    Role::Grab
}

fn roles(part: u32) -> Role {
    if part == WALL {
        Role::Cover
    } else {
        Role::Grab
    }
}

fn ahead() -> Ray {
    Ray::new(Vec3::ZERO, Vec3::NEG_Z)
}

fn number(hit: Option<Hit>) -> Option<usize> {
    hit.map(|h| h.id().thing())
}

#[test]
fn a_picture_point_is_hit_where_it_is_shown() {
    let skew = Lens {
        left: -1.3,
        right: 0.7,
        up: 0.9,
        down: -0.6,
    };
    let head = View {
        at: vec3(2.0, 1.0, -4.0),
        turned: Quat::from_euler(glam::EulerRot::YXZ, 2.1, -0.4, 0.3),
        lens: skew,
    };
    let points = [(0.5, 0.5), (0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
    for view in head.pair(0.064).into_iter().chain([head]) {
        let see: Mat4 = view.matrix();
        for point in points.map(|(x, y)| vec2(x, y)) {
            let ray = view.ray(point);
            let shown = see.project_point3(ray.at(7.0));
            let back = vec2(shown.x + 1.0, 1.0 - shown.y) * 0.5;
            assert!(back.abs_diff_eq(point, 1e-4), "{point} shows at {back}");

            let target = picker(vec![cube(ray.at(7.0))]);
            let hit = target.pick(view.ray(point), 0.0, all).expect("a hit");
            let off = see.project_point3(hit.at()) - shown;
            assert!(off.truncate().length() < 1e-4, "{off}");
        }
    }
}

#[test]
fn the_nearest_thing_wins() {
    let scene = picker(vec![cube(vec3(0.0, 0.0, -9.0)), cube(vec3(0.0, 0.0, -4.0))]);
    let hit = scene.pick(ahead(), 0.0, all).expect("a hit");
    assert_eq!((hit.id().group(), hit.id().thing()), (0, 1));
    assert!((hit.distance() - 3.5).abs() < 1e-4);
    assert!(hit.at().abs_diff_eq(vec3(0.0, 0.0, -3.5), 1e-4));
    assert!(hit.normal().abs_diff_eq(Vec3::Z, 1e-4));
}

#[test]
fn a_wall_covers_without_being_a_target() {
    let scene = walled(vec![cube(vec3(0.5, 0.0, -6.0))]);
    let at_cube = Ray::new(Vec3::ZERO, vec3(0.5, 0.0, -6.0));
    assert!(scene.pick(at_cube, 0.0, roles).is_none());
    assert_eq!(
        scene.pick(at_cube, 0.0, all).map(|h| h.id().group()),
        Some(1)
    );
    let open = |part| if part == WALL { Role::Pass } else { Role::Grab };
    assert_eq!(number(scene.pick(at_cube, 0.0, open)), Some(0));
}

#[test]
fn stretched_and_turned_things() {
    // A thin rod along x, turned upright.
    let rod = thing(
        vec3(0.0, 0.0, -5.0),
        vec3(4.0, 0.2, 0.2),
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    );
    let scene = picker(vec![rod]);
    let towards = |x, y| Ray::new(Vec3::ZERO, vec3(x, y, -4.9));
    assert!(scene.pick(towards(0.0, 1.9), 0.0, all).is_some());
    assert!(scene.pick(towards(1.9, 0.0), 0.0, all).is_none());

    // A slab turned by 45 degrees shows its slope in the normal.
    let turn = Quat::from_rotation_y(0.7);
    let slab = picker(vec![thing(vec3(0.0, 0.0, -5.0), vec3(3.0, 1.0, 0.1), turn)]);
    let hit = slab.pick(ahead(), 0.0, all).expect("a hit");
    assert!(hit.normal().abs_diff_eq(turn * Vec3::Z, 1e-4));
}

#[test]
fn a_mirrored_thing_is_hit_outside() {
    let mirrored = thing(vec3(0.0, 0.0, -5.0), vec3(-1.0, 1.0, 1.0), Quat::IDENTITY);
    let hit = picker(vec![mirrored])
        .pick(ahead(), 0.0, all)
        .expect("a hit");
    assert!((hit.distance() - 4.5).abs() < 1e-4);
    assert!(hit.normal().abs_diff_eq(Vec3::Z, 1e-4));
}

#[test]
fn solids_have_one_side_and_sheets_two() {
    let mut flat = Mesh::default();
    flat.face([
        vec3(-1.0, -1.0, 0.0),
        vec3(1.0, -1.0, 0.0),
        vec3(1.0, 1.0, 0.0),
        vec3(-1.0, 1.0, 0.0),
    ]);
    let behind = Ray::new(vec3(0.0, 0.0, -2.0), Vec3::Z);
    for (layer, seen) in [(Layer::Bare, false), (Layer::Sheet, true)] {
        let mut props = Props::default();
        props.add(BOX, layer, flat.clone(), vec![cube(Vec3::ZERO)]);
        let scene = Picker::new(&props);
        assert_eq!(scene.pick(behind, 0.0, all).is_some(), seen);
    }
}

#[test]
fn a_miss_is_nothing() {
    let scene = picker(vec![cube(vec3(0.0, 0.0, -5.0))]);
    let back = Ray::new(Vec3::ZERO, Vec3::Z);
    assert!(scene.pick(back, 0.0, all).is_none());
    assert!(scene.pick(back, 0.3, all).is_none());
    assert!(
        Picker::new(&Props::default())
            .pick(ahead(), 0.3, all)
            .is_none()
    );
}

#[test]
fn slack_takes_the_nearest_by_angle() {
    // Gaps to the ray: 0.3 m at 5 m, 0.5 m at 20 m (the smaller angle).
    let scene = picker(vec![
        cube(vec3(0.8, 0.0, -5.0)),
        cube(vec3(-1.0, 0.0, -20.0)),
    ]);
    assert!(scene.pick(ahead(), 0.0, all).is_none());
    assert!(scene.pick(ahead(), 0.01, all).is_none());
    assert_eq!(number(scene.pick(ahead(), 0.1, all)), Some(1));
    let near = scene.pick(ahead(), 0.1, all).expect("a hit");
    assert!((near.at().x + 0.5).abs() < 1e-3, "{}", near.at());
}

#[test]
fn a_direct_hit_beats_a_near_one() {
    let scene = picker(vec![
        cube(vec3(0.56, 0.0, -3.0)),
        cube(vec3(0.0, 0.0, -30.0)),
    ]);
    assert_eq!(number(scene.pick(ahead(), 0.1, all)), Some(1));
}

#[test]
fn slack_takes_nothing_covered() {
    let scene = walled(vec![cube(vec3(0.7, 0.0, -6.0))]);
    assert!(scene.pick(ahead(), 0.2, roles).is_none());
    // The ray ends on a wall, the thing before it is taken all the same.
    let scene = walled(vec![cube(vec3(-0.6, 0.0, -2.0))]);
    let at_wall = Ray::new(Vec3::ZERO, vec3(0.05, 0.0, -3.0));
    assert_eq!(number(scene.pick(at_wall, 0.1, roles)), Some(0));
}

#[test]
fn things_move_come_and_go() {
    let mut props = Props::default();
    props.add(
        BOX,
        Layer::Solid,
        block(0.0),
        vec![cube(vec3(0.0, 0.0, -5.0))],
    );
    let mut scene = Picker::new(&props);
    let first = Id::new(0, 0);
    let mut seen = |props: &Props| {
        scene.follow(props);
        number(scene.pick(ahead(), 0.0, all))
    };
    props.set(first, cube(vec3(9.0, 0.0, -5.0)));
    assert_eq!(seen(&props), None);
    props.set(first, cube(vec3(0.0, 0.0, -8.0)));
    assert_eq!(seen(&props), Some(0));

    let second = props.insert(0, cube(vec3(0.0, 0.0, -3.0)));
    assert_eq!(second, Id::new(0, 1));
    assert_eq!(seen(&props), Some(1));

    props.remove(second);
    props.remove(second);
    props.set(second, cube(vec3(0.0, 0.0, -2.0)));
    assert_eq!(seen(&props), Some(0));
    // The last one takes the removed one's place and keeps its number.
    let third = props.insert(0, cube(vec3(4.0, 0.0, -3.0)));
    assert_eq!(third, second);
    let fourth = props.insert(0, cube(vec3(0.0, 0.0, -2.0)));
    assert_eq!(fourth, Id::new(0, 2));
    props.remove(first);
    assert_eq!(seen(&props), Some(2));
}

#[test]
fn a_ray_meets_a_plane() {
    let down = Ray::new(vec3(0.0, 2.0, 0.0), vec3(1.0, -1.0, 0.0));
    let met = down.on_plane(Vec3::ZERO, Vec3::Y).expect("meets");
    assert!(met.abs_diff_eq(vec3(2.0, 0.0, 0.0), 1e-5));
    assert!(down.on_plane(vec3(0.0, 3.0, 0.0), Vec3::Y).is_none());
    assert!(ahead().on_plane(vec3(0.0, -1.0, 0.0), Vec3::Y).is_none());
}

/// Every front triangle of every thing, in the scene's space: no boxes, no order.
fn stubborn(props: &Props, ray: &Ray) -> Option<(f32, Id)> {
    let mut best: Option<(f32, Id)> = None;
    for (g, group) in props.groups().iter().enumerate() {
        for (t, thing) in group.things().iter().enumerate() {
            let by = thing.place();
            let turn = by.matrix3.determinant().signum();
            for face in group.mesh().order.as_chunks::<3>().0 {
                let [a, b, c] =
                    face.map(|i| by.transform_point3(group.mesh().corners[i as usize].at));
                // Its winding's normal; a mirrored thing's points inwards.
                let normal = (b - a).cross(c - a);
                let closing = normal.dot(ray.way());
                if closing * turn >= 0.0 {
                    continue;
                }
                let distance = normal.dot(a - ray.from()) / closing;
                let p = ray.at(distance);
                let inside = [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|&(u, v)| (v - u).cross(p - u).dot(normal) >= 0.0);
                if inside && distance >= 0.0 && best.is_none_or(|b| distance < b.0) {
                    best = Some((distance, Id::new(g, t)));
                }
            }
        }
    }
    best
}

/// The same numbers on every run.
fn dice(n: &mut f32) -> f32 {
    *n += 1.0;
    hash(*n)
}

fn spread(n: &mut f32, wide: f32) -> Vec3 {
    (vec3(dice(n), dice(n), dice(n)) - 0.5) * wide
}

#[test]
fn agrees_with_trying_every_triangle() {
    let mut n = 0.0;
    let mut props = Props::default();
    for mesh in [block(0.1), ball(6), tube(0.0, 7)] {
        let things = (0..40)
            .map(|_| {
                let size = Vec3::splat(0.3) + spread(&mut n, 1.0).abs() * 4.0;
                let flip = if dice(&mut n) > 0.8 { -1.0 } else { 1.0 };
                let turn = Quat::from_scaled_axis(spread(&mut n, 6.0));
                thing(spread(&mut n, 20.0), size * vec3(flip, 1.0, 1.0), turn)
            })
            .collect();
        props.add(BOX, Layer::Solid, mesh, things);
    }
    let scene = Picker::new(&props);
    let mut hits = 0;
    for i in 0..500 {
        let from = spread(&mut n, 30.0);
        let ray = Ray::new(from, spread(&mut n, 12.0) - from);
        let ours = scene.pick(ray, 0.0, all);
        let known = stubborn(&props, &ray);
        assert_eq!(ours.map(|h| h.id()), known.map(|k| k.1), "ray {i}");
        if let (Some(ours), Some(known)) = (ours, known) {
            assert!((ours.distance() - known.0).abs() < 1e-3, "ray {i}");
            hits += 1;
        }
    }
    assert!(hits > 100, "only {hits} hits");
}

/// What a ray costs must not grow with the triangles of a mesh: counted, not timed.
#[test]
fn a_ray_tries_few_of_many_triangles() {
    let mut flat = Mesh::default();
    flat.face([
        vec3(-1.0, -1.0, 0.0),
        vec3(1.0, -1.0, 0.0),
        vec3(1.0, 1.0, 0.0),
        vec3(-1.0, 1.0, 0.0),
    ]);
    let fine = flat.refined(|_| 0.04);
    let triangles = fine.order.len() / 3;
    assert!(triangles > 5000, "{triangles}");
    let mut props = Props::default();
    props.add(BOX, Layer::Solid, fine, vec![cube(vec3(0.0, 0.0, -3.0))]);
    let scene = Picker::new(&props);

    for (x, y) in [(0.0, 0.0), (0.31, -0.17), (-0.9, 0.9), (0.99, 0.0)] {
        let before = tried();
        let ray = Ray::new(Vec3::ZERO, vec3(x, y, -3.0));
        assert!(scene.pick(ray, 0.0, all).is_some(), "{x} {y}");
        let count = tried() - before;
        assert!(count <= 100, "{count} of {triangles} triangles tried");
    }
}

/// The boxes change what a ray costs, never what it meets.
#[test]
fn the_tree_meets_what_trying_every_triangle_meets() {
    let mut n = 0.0;
    let mut hits = 0;
    for layer in [Layer::Solid, Layer::Sheet] {
        let mut props = Props::default();
        props.add(BOX, layer, boulder(3.0, 24), vec![cube(Vec3::ZERO)]);
        let scene = Picker::new(&props);
        let shapes = &scene.groups[0];
        let stand = shapes.stands[0].as_ref().expect("stands");
        for i in 0..2000 {
            // From outside and from inside.
            let from = spread(&mut n, if i % 2 == 0 { 4.0 } else { 0.4 });
            let ray = Ray::new(from, spread(&mut n, 0.8) - from);
            let (from, way) = (Vec3A::from(ray.from()), Vec3A::from(ray.way()));
            let known = shapes
                .faces
                .iter()
                .filter_map(|face| Some((met(face, from, way, shapes.sides)?, *face)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(stand.meet(shapes, &ray, f32::INFINITY), known, "ray {i}");
            hits += usize::from(known.is_some());
        }
    }
    assert!(hits > 1000, "only {hits} hits");
}
