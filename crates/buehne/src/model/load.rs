//! From a file to a `Model`: the tree of nodes, their meshes with their materials, the bones
//! and the clips.

use std::ops::Range;

use glam::{Affine3A, Mat4, Quat, Vec3, Vec4, vec3};

use super::file::File;
use super::json::{Material, Node, Primitive, Sampler, Target};
use super::rig::{Between, Bone, Clip, Joint, Moves, Rig, Scratch, Track, Trs};
use super::{Model, Pose, Sides, Vertex, moved};
use crate::mesh::{self, Mesh};
use crate::picture::IDS;

// What a file may ask for at most.
const MOST_NODES: usize = 4096;
const MOST_VERTICES: usize = 500_000;
const MOST_CORNERS: usize = 1_500_000;
/// Matrices a moving figure needs; one that stands still is baked and may have more parts.
const MOST_BONES: usize = 256;
const MOST_PARTS: usize = 16_384;
const MOST_CLIPS: usize = 64;
/// Keys of all tracks of all clips.
const MOST_KEYS: usize = 1_000_000;
const MOST_IMAGES: usize = 64;
/// Poses of each clip the hull of a moving model is measured in.
const SAMPLES: usize = 24;

/// glTF's number for a list of triangles.
const TRIANGLES: u32 = 4;
const EMISSIVE: &str = "KHR_materials_emissive_strength";

/// What grows while the file is read.
#[derive(Default)]
struct Build {
    vertices: Vec<Vertex>,
    order: Vec<u32>,
    rig: Rig,
    both: bool,
    worn: Vec<(Range<usize>, usize)>,
    left_out: Vec<&'static str>,
}

impl Build {
    fn leave(&mut self, what: &'static str) {
        if !self.left_out.contains(&what) {
            self.left_out.push(what);
        }
    }
}

/// The nodes to show, parents first.
struct Tree {
    /// File's node numbers in the order of `Rig::joints`.
    nodes: Vec<usize>,
    /// Where a file's node stands there.
    place: Vec<Option<usize>>,
}

pub fn model(bytes: &[u8]) -> Result<Model, String> {
    let file = File::open(bytes)?;
    if let Some(other) = file.doc.extensions_required.iter().find(|e| *e != EMISSIVE) {
        return Err(format!("the file needs {other}, which is not read"));
    }
    let mut build = Build::default();
    let tree = tree(&file, &mut build.rig)?;
    for (joint, &node) in tree.nodes.iter().enumerate() {
        meshes(&file, &tree, node, joint, &mut build)?;
    }
    if build.order.is_empty() {
        return Err("no triangles in the file".into());
    }
    clips(&file, &tree, &mut build)?;
    finish(&file, build)
}

/// The scene's nodes (all without a parent, if it names none), breadth first. A node met
/// twice is a loop or has two parents.
fn tree(file: &File, rig: &mut Rig) -> Result<Tree, String> {
    let nodes = &file.doc.nodes;
    if nodes.len() > MOST_NODES {
        return Err("too many nodes".into());
    }
    let mut child = vec![false; nodes.len()];
    for &at in nodes.iter().flat_map(|n| &n.children) {
        *child.get_mut(at).ok_or("no such node")? = true;
    }
    let scene = file.doc.scenes.get(file.doc.scene.unwrap_or(0));
    let roots: Vec<usize> = match scene {
        Some(scene) => scene.nodes.clone(),
        None => (0..nodes.len()).filter(|&i| !child[i]).collect(),
    };

    let mut tree = Tree {
        nodes: Vec::new(),
        place: vec![None; nodes.len()],
    };
    for root in roots {
        tree.add(nodes, rig, root, None)?;
    }
    let mut at = 0;
    while at < tree.nodes.len() {
        for &child in &nodes[tree.nodes[at]].children {
            tree.add(nodes, rig, child, Some(at))?;
        }
        at += 1;
    }
    Ok(tree)
}

impl Tree {
    fn add(
        &mut self,
        nodes: &[Node],
        rig: &mut Rig,
        node: usize,
        parent: Option<usize>,
    ) -> Result<(), String> {
        let what = nodes.get(node).ok_or("no such node")?;
        if self.place[node].is_some() {
            return Err("a node in two places".into());
        }
        self.place[node] = Some(self.nodes.len());
        self.nodes.push(node);
        rig.joints.push(joint(what, parent)?);
        Ok(())
    }
}

fn joint(node: &Node, parent: Option<usize>) -> Result<Joint, String> {
    let fixed = node
        .matrix
        .map(|m| Affine3A::from_mat4(Mat4::from_cols_array(&m)));
    let rest = Trs {
        at: node.translation.map_or(Vec3::ZERO, Vec3::from),
        turn: node.rotation.map_or(Quat::IDENTITY, |q| {
            Quat::from_vec4(Vec4::from(q).normalize_or(Vec4::W))
        }),
        size: node.scale.map_or(Vec3::ONE, Vec3::from),
    };
    let sound = rest.at.is_finite() && rest.size.is_finite();
    if !sound || fixed.is_some_and(|m| !m.is_finite()) {
        return Err("a node at no place".into());
    }
    Ok(Joint {
        parent,
        rest,
        fixed,
    })
}

/// The bones the vertices of `node` hang on: its skin's, or the node itself. Returns where
/// they begin among the rig's bones, and how many.
fn bones(
    file: &File,
    tree: &Tree,
    node: usize,
    joint: usize,
    rig: &mut Rig,
) -> Result<(usize, usize), String> {
    let first = rig.bones.len();
    let Some(skin) = file.doc.nodes[node].skin else {
        rig.bones.push(Bone {
            joint,
            bind: Affine3A::IDENTITY,
        });
        return Ok((first, 1));
    };
    let skin = file.doc.skins.get(skin).ok_or("no such skin")?;
    let count = skin.joints.len();
    if count == 0 || count > MOST_BONES {
        return Err("a skin of too many bones, or none".into());
    }
    let binds = match skin.inverse_bind_matrices {
        Some(at) => file.numbers(at, 16, MOST_BONES)?,
        None => Vec::new(),
    };
    for (i, &of) in skin.joints.iter().enumerate() {
        let joint = tree.place.get(of).copied().flatten();
        let joint = joint.ok_or("a bone outside the scene")?;
        let bind = if binds.is_empty() {
            Affine3A::IDENTITY
        } else {
            let m = binds
                .get(i * 16..i * 16 + 16)
                .ok_or("a bone without bind")?;
            let m: [f32; 16] = std::array::from_fn(|k| m[k] as f32);
            Affine3A::from_mat4(Mat4::from_cols_array(&m))
        };
        rig.bones.push(Bone { joint, bind });
    }
    Ok((first, count))
}

fn meshes(
    file: &File,
    tree: &Tree,
    node: usize,
    joint: usize,
    build: &mut Build,
) -> Result<(), String> {
    let Some(mesh) = file.doc.nodes[node].mesh else {
        return Ok(());
    };
    let mesh = file.doc.meshes.get(mesh).ok_or("no such mesh")?;
    let (first, count) = bones(file, tree, node, joint, &mut build.rig)?;
    if build.rig.bones.len() > MOST_PARTS {
        return Err("too many bones".into());
    }
    let skinned = file.doc.nodes[node].skin.is_some();
    for primitive in &mesh.primitives {
        if primitive.mode.unwrap_or(TRIANGLES) != TRIANGLES {
            build.leave("lines, points and strips");
            continue;
        }
        if primitive.attributes.contains_key("JOINTS_1") {
            build.leave("more than four bones a corner");
        }
        if !primitive.targets.is_empty() {
            build.leave("morph targets");
        }
        let from = build.vertices.len();
        let painted = paint(file, primitive, build)?;
        let vertices = corners(file, primitive, painted)?;
        if from + vertices.len() > MOST_VERTICES {
            return Err("too many corners".into());
        }
        build.vertices.extend(vertices);
        let added = &mut build.vertices[from..];
        hang(file, primitive, added, skinned.then_some(count), first)?;
        triangles(file, primitive, from, build)?;
    }
    Ok(())
}

/// What a material makes of every corner that wears it.
#[derive(Clone, Copy)]
struct Paint {
    colour: Vec3,
    glow: Vec3,
    rough: f32,
    metal: f32,
}

fn paint(file: &File, primitive: &Primitive, build: &mut Build) -> Result<Paint, String> {
    let default = Material::default();
    let material = match primitive.material {
        Some(at) => file.doc.materials.get(at).ok_or("no such material")?,
        None => &default,
    };
    let pbr = &material.pbr_metallic_roughness;
    let strength = material.extensions.emissive_strength.as_ref();
    let strength = strength.map_or(1.0, |s| s.emissive_strength);
    let paint = Paint {
        colour: Vec4::from(pbr.base_color_factor).truncate(),
        glow: Vec3::from(material.emissive_factor) * strength,
        rough: pbr.roughness_factor.clamp(0.0, 1.0),
        metal: pbr.metallic_factor.clamp(0.0, 1.0),
    };
    if !paint.colour.is_finite() || !paint.glow.is_finite() {
        return Err("a colour that is none".into());
    }

    build.both |= material.double_sided;
    if material.normal_texture.is_some() || pbr.metallic_roughness_texture.is_some() {
        build.leave("normal and roughness pictures");
    }
    if material.emissive_texture.is_some() {
        build.leave("glow pictures");
    }
    if material.occlusion_texture.is_some() {
        build.leave("occlusion pictures");
    }
    if pbr.base_color_texture.is_some() && pictured(file, material).is_none() {
        build.leave("pictures by other coordinates or of an unknown kind");
    }
    if material
        .alpha_mode
        .as_deref()
        .is_some_and(|m| m != "OPAQUE")
    {
        build.leave("see-through materials");
    }
    Ok(paint)
}

/// The primitive's corners: places, normals, coordinates and colours.
fn corners(file: &File, primitive: &Primitive, paint: Paint) -> Result<Vec<Vertex>, String> {
    let attribute = |name: &str| primitive.attributes.get(name).copied();
    let at = attribute("POSITION").ok_or("a mesh without places")?;
    let at = file.numbers(at, 3, MOST_VERTICES)?;
    let count = at.len() / 3;
    let optional = |name: &str, width: usize| -> Result<Option<Vec<f64>>, String> {
        let Some(found) = attribute(name) else {
            return Ok(None);
        };
        let numbers = file.numbers(found, width, MOST_VERTICES)?;
        if numbers.len() != count * width {
            return Err(format!("{name} of another length than the places"));
        }
        Ok(Some(numbers))
    };
    let normal = optional("NORMAL", 3)?;
    let uv = optional("TEXCOORD_0", 2)?;
    let width = match attribute("COLOR_0") {
        Some(found) if file.accessor(found)?.kind == "VEC4" => 4,
        _ => 3,
    };
    let colour = optional("COLOR_0", width)?;

    let three = |of: &[f64], i: usize, width: usize| {
        vec3(
            of[i * width] as f32,
            of[i * width + 1] as f32,
            of[i * width + 2] as f32,
        )
    };
    Ok((0..count)
        .map(|i| {
            let own = colour.as_ref().map(|c| three(c, i, width));
            Vertex {
                at: three(&at, i, 3),
                normal: normal.as_ref().map_or(Vec3::ZERO, |n| three(n, i, 3)),
                uv: uv
                    .as_ref()
                    .map_or([0.0; 2], |u| [u[i * 2] as f32, u[i * 2 + 1] as f32]),
                colour: paint.colour * own.unwrap_or(Vec3::ONE),
                glow: paint.glow,
                surface: vec3(paint.rough, paint.metal, IDS as f32),
                bones: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            }
        })
        .collect())
}

/// Hangs the corners on their bones: by the file's joints and weights (`of` bones in the
/// skin), else on the node's one. `first`: where these bones begin.
fn hang(
    file: &File,
    primitive: &Primitive,
    vertices: &mut [Vertex],
    of: Option<usize>,
    first: usize,
) -> Result<(), String> {
    let attribute = |name: &str| primitive.attributes.get(name).copied();
    let found = attribute("JOINTS_0").zip(attribute("WEIGHTS_0"));
    let Some(((joints, weights), of)) = found.zip(of) else {
        for vertex in vertices {
            vertex.bones = [first as u16; 4];
        }
        return Ok(());
    };
    let joints = file.numbers(joints, 4, MOST_VERTICES)?;
    let weights = file.numbers(weights, 4, MOST_VERTICES)?;
    if joints.len() != vertices.len() * 4 || weights.len() != joints.len() {
        return Err("weights of another length than the places".into());
    }
    let each = joints.as_chunks::<4>().0.iter();
    for (vertex, (joints, weights)) in vertices
        .iter_mut()
        .zip(each.zip(weights.as_chunks::<4>().0))
    {
        let weights = weights.map(|w| (w as f32).max(0.0));
        let sum: f32 = weights.iter().sum();
        for i in 0..4 {
            let joint = joints[i] as usize;
            if weights[i] > 0.0 && joint >= of {
                return Err("a corner on a bone there is not".into());
            }
            vertex.bones[i] = (first + joint.min(of - 1)) as u16;
        }
        // Weights that say nothing: the first bone alone.
        vertex.weights = if sum > 1e-6 && sum.is_finite() {
            weights.map(|w| w / sum)
        } else {
            [1.0, 0.0, 0.0, 0.0]
        };
    }
    Ok(())
}

/// The primitive's triangles, its corners beginning at `from`.
fn triangles(
    file: &File,
    primitive: &Primitive,
    from: usize,
    build: &mut Build,
) -> Result<(), String> {
    let count = build.vertices.len() - from;
    let order: Vec<usize> = match primitive.indices {
        Some(at) => {
            let numbers = file.numbers(at, 1, MOST_CORNERS)?;
            numbers.into_iter().map(|n| n as usize).collect()
        }
        None => (0..count).collect(),
    };
    if order.iter().any(|&i| i >= count) {
        return Err("a triangle past the corners".into());
    }
    if build.order.len() + order.len() > MOST_CORNERS {
        return Err("too many triangles".into());
    }
    let whole = order.len() / 3 * 3;
    build
        .order
        .extend(order[..whole].iter().map(|&i| (from + i) as u32));
    let material = primitive.material.and_then(|m| file.doc.materials.get(m));
    if let Some(image) = material.and_then(|m| pictured(file, m)) {
        build.worn.push((from..build.vertices.len(), image));
    }
    if !primitive.attributes.contains_key("NORMAL") {
        normals(
            &mut build.vertices,
            &build.order[build.order.len() - whole..],
        );
    }
    Ok(())
}

/// The image a material's colour comes from, if it lies by `TEXCOORD_0`.
fn pictured(file: &File, material: &Material) -> Option<usize> {
    let slot = material
        .pbr_metallic_roughness
        .base_color_texture
        .as_ref()?;
    if slot.tex_coord != 0 {
        return None;
    }
    // None for a kind only an extension names (WebP, Basis).
    file.doc.textures.get(slot.index)?.source
}

/// Each corner's normal the mean of the faces around it.
fn normals(vertices: &mut [Vertex], order: &[u32]) {
    for face in order.as_chunks::<3>().0 {
        let [a, b, c] = face.map(|i| vertices[i as usize].at);
        let across = (b - a).cross(c - a);
        for &i in face {
            vertices[i as usize].normal += across;
        }
    }
}

fn clips(file: &File, tree: &Tree, build: &mut Build) -> Result<(), String> {
    if file.doc.animations.len() > MOST_CLIPS {
        return Err("too many clips".into());
    }
    let mut keys = 0;
    for animation in &file.doc.animations {
        let mut clip = Clip {
            name: animation.name.clone(),
            long: 0.0,
            tracks: Vec::new(),
        };
        for channel in &animation.channels {
            let sampler = animation.samplers.get(channel.sampler);
            let sampler = sampler.ok_or("no such sampler")?;
            let Some((joint, moves)) = aimed(&channel.target, tree, build) else {
                continue;
            };
            let track = track(file, sampler, joint, moves, MOST_KEYS - keys, build)?;
            keys += track.times.len();
            clip.long = clip.long.max(track.times[track.times.len() - 1]);
            clip.tracks.push(track);
        }
        if !clip.tracks.is_empty() {
            build.rig.clips.push(clip);
        }
    }
    Ok(())
}

/// Which node of the scene a channel moves, and what of it; None for what is not played.
fn aimed(target: &Target, tree: &Tree, build: &mut Build) -> Option<(usize, Moves)> {
    let moves = match target.path.as_str() {
        "translation" => Moves::Place,
        "rotation" => Moves::Turn,
        "scale" => Moves::Size,
        _ => {
            build.leave("clips of morph targets");
            return None;
        }
    };
    let joint = target.node?;
    Some((tree.place.get(joint).copied().flatten()?, moves))
}

/// The keys of one sampler, `most` at most.
fn track(
    file: &File,
    sampler: &Sampler,
    joint: usize,
    moves: Moves,
    most: usize,
    build: &mut Build,
) -> Result<Track, String> {
    let (between, each, value) = match sampler.interpolation.as_deref() {
        Some("STEP") => (Between::Step, 1, 0),
        // Tangent, value, tangent: the value alone.
        Some("CUBICSPLINE") => {
            build.leave("the curves of cubic splines");
            (Between::Line, 3, 1)
        }
        _ => (Between::Line, 1, 0),
    };
    let times = file.numbers(sampler.input, 1, most)?;
    let times: Vec<f32> = times.into_iter().map(|t| t as f32).collect();
    if times.windows(2).any(|w| w[1] < w[0]) || times[0] < 0.0 {
        return Err("keys out of order".into());
    }
    let width = if moves == Moves::Turn { 4 } else { 3 };
    let numbers = file.numbers(sampler.output, width, times.len() * each)?;
    if numbers.len() != times.len() * each * width {
        return Err("values of another number than the keys".into());
    }
    let values = numbers
        .chunks_exact(width)
        .skip(value)
        .step_by(each)
        .map(|v| {
            let mut four = [0.0; 4];
            for (to, from) in four.iter_mut().zip(v) {
                *to = *from as f32;
            }
            Vec4::from_array(four)
        })
        .collect();
    Ok(Track {
        joint,
        moves,
        between,
        times,
        values,
    })
}

/// A box around the figure in every pose of every clip: each bone's corners in a box, the
/// boxes moved. A blend of bones lies within what they move on their own.
fn reach(vertices: &[Vertex], rig: &Rig, room: &mut Scratch) -> Result<(Vec3, Vec3), String> {
    let empty = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut boxes = vec![empty; rig.bones.len()];
    for v in vertices {
        for (&bone, &weight) in v.bones.iter().zip(&v.weights) {
            if weight > 0.0 {
                let held = &mut boxes[usize::from(bone)];
                *held = (held.0.min(v.at), held.1.max(v.at));
            }
        }
    }

    let (mut low, mut high) = empty;
    let poses = rig.clips.iter().enumerate().flat_map(|(clip, c)| {
        (0..SAMPLES).map(move |i| Pose::at(clip, c.long * i as f32 / SAMPLES as f32))
    });
    for pose in std::iter::once(Pose::default()).chain(poses) {
        for (m, held) in rig.pose(&pose, room).zip(&boxes) {
            if held.0.x > held.1.x {
                continue;
            }
            for i in 0..8 {
                let pick = |k: usize| if i >> k & 1 == 0 { held.0 } else { held.1 };
                let at = m.transform_point3(vec3(pick(0).x, pick(1).y, pick(2).z));
                // `min` and `max` forget a NaN.
                if !at.is_finite() {
                    return Err("a clip moves corners to no place".into());
                }
                (low, high) = (low.min(at), high.max(at));
            }
        }
    }
    Ok((low, high))
}

/// Bakes what does not move, measures, and takes the pictures.
fn finish(file: &File, mut build: Build) -> Result<Model, String> {
    let mut room = Scratch::default();
    let rest: Vec<Affine3A> = build.rig.pose(&Pose::default(), &mut room).collect();
    // A mirrored node turns its faces inside out: turn their corners back.
    for face in build.order.as_chunks_mut::<3>().0 {
        let bone = build.vertices[face[0] as usize].bones[0];
        if rest[usize::from(bone)].matrix3.determinant() < 0.0 {
            face.swap(1, 2);
        }
    }

    let stand: Vec<(Vec3, Vec3)> = build.vertices.iter().map(|v| moved(v, &rest)).collect();
    // One by one: `min` and `max` forget a NaN.
    if stand.iter().any(|(at, _)| !at.is_finite()) {
        return Err("corners at no place".into());
    }
    let bounds = stand.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), (at, _)| (low.min(*at), high.max(*at)),
    );

    let moving = !build.rig.clips.is_empty();
    if moving && build.rig.bones.len() > MOST_BONES {
        return Err("too many bones".into());
    }
    let hull = if moving {
        let (low, high) = reach(&build.vertices, &build.rig, &mut room)?;
        let by = Affine3A::from_translation((low + high) * 0.5) * Affine3A::from_scale(high - low);
        let mut hull = Mesh::default();
        hull.join(&mesh::block(0.0), by, Vec3::ONE);
        hull
    } else {
        for (vertex, (at, normal)) in build.vertices.iter_mut().zip(stand) {
            (vertex.at, vertex.normal) = (at, normal);
        }
        let mut hull = Mesh::default();
        for v in &build.vertices {
            hull.corner(v.at, v.normal, v.uv.into());
        }
        hull.order.clone_from(&build.order);
        hull
    };

    Ok(Model {
        images: images(file, &mut build)?,
        vertices: build.vertices,
        order: build.order,
        sides: if build.both {
            Sides::Both
        } else {
            Sides::Front
        },
        rig: moving.then_some(build.rig),
        bounds,
        hull,
        worn: build.worn,
        left_out: build.left_out,
    })
}

fn images(file: &File, build: &mut Build) -> Result<Vec<Vec<u8>>, String> {
    if file.doc.images.len() > MOST_IMAGES {
        return Err("too many pictures".into());
    }
    // Copied once each: together no more than the file.
    let mut left = MOST_VERTICES * size_of::<Vertex>();
    let mut images = Vec::new();
    for image in &file.doc.images {
        let Some(view) = image.buffer_view else {
            build.leave("pictures outside the file");
            images.push(Vec::new());
            continue;
        };
        let (bytes, _) = file.view(view)?;
        left = left.checked_sub(bytes.len()).ok_or("pictures too large")?;
        images.push(bytes.to_vec());
    }
    Ok(images)
}
