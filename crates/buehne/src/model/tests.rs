//! Poses as numbers: smooth changes, and the same movement at any frame rate.

use glam::{Affine3A, Vec4};

use super::*;

const FIGURE: &[u8] = include_bytes!("../../tests/models/figure.glb");

fn figure() -> Model {
    Model::from_glb(FIGURE).unwrap_or_else(|why| panic!("{why}"))
}

fn rows_of(model: &Model, pose: &Pose) -> Vec<Vec4> {
    let mut out = Vec::new();
    model.write_pose(pose, &mut Room::default(), &mut out);
    assert_eq!(out.len(), model.bones() * 3);
    out
}

fn apart(a: &[Vec4], b: &[Vec4]) -> f32 {
    let far = a.iter().zip(b).map(|(a, b)| (*a - *b).abs().max_element());
    far.fold(0.0, f32::max)
}

#[test]
fn a_change_of_clips_never_jumps() {
    let model = figure();
    let [walk, dance, idle] = ["walk", "dance", "idle"].map(|n| model.clip(n).expect("a clip"));
    let mut pose = Pose::default();
    let mut before = rows_of(&model, &pose);
    let mut worst: f32 = 0.0;
    for frame in 0..600 {
        // Changes while earlier ones still run, too.
        match frame {
            10 => pose.change(walk, 0.3),
            100 => pose.change(dance, 0.5),
            105 => pose.change(idle, 0.5),
            110 => pose.change(walk, 0.5),
            300 => pose.change(dance, 1.0),
            _ => {}
        }
        pose.step(&model, 1.0 / 60.0, 1.0);
        let now = rows_of(&model, &pose);
        worst = worst.max(apart(&before, &now));
        before = now;
    }
    assert!(worst < 0.2, "a jump of {worst}");
    assert_eq!(pose.current(), Some(dance));
    assert!(worst > 0.01, "nothing moved");
}

#[test]
fn the_frame_rate_changes_nothing() {
    let model = figure();
    let [walk, dance] = ["walk", "dance"].map(|n| model.clip(n).expect("a clip"));
    let lived = |rate: u32| {
        let mut pose = Pose::at(walk, 0.0);
        let step = |pose: &mut Pose| pose.step(&model, 1.0 / rate as f32, 1.3);
        (0..rate).for_each(|_| step(&mut pose));
        pose.change(dance, 0.8);
        (0..rate / 2).for_each(|_| step(&mut pose));
        rows_of(&model, &pose)
    };
    let known = lived(60);
    for rate in [30, 90, 144] {
        let off = apart(&known, &lived(rate));
        assert!(off < 2e-3, "{rate} frames a second: {off}");
    }
}

#[test]
fn a_figure_stands_on_its_feet_a_man_high() {
    let model = figure();
    let (low, high) = model.bounds();
    assert!(
        low.y.abs() < 0.02 && (1.7..1.95).contains(&high.y),
        "{low} {high}"
    );
    assert!(model.left_out().is_empty(), "{:?}", model.left_out());
    assert!((model.length(model.clip("dance").expect("dance")) - 2.0).abs() < 1e-3);

    // The box a ray meets holds every pose.
    let rest = [Affine3A::IDENTITY];
    let hull = model.hull();
    let reach = hull.corners.iter().fold(0.0, |far: f32, c| far.max(c.at.y));
    assert!(reach >= moved(&model.vertices()[0], &rest).0.y && reach > high.y - 0.01);
}

/// The test models' own faces: each turns the side its normals point to outwards, else the
/// card culls what should be seen.
#[test]
fn the_models_faces_look_where_their_normals_do() {
    for bytes in [
        include_bytes!("../../tests/models/box.glb").as_slice(),
        include_bytes!("../../tests/models/card.glb"),
        include_bytes!("../../tests/models/tube.glb"),
        FIGURE,
    ] {
        let model = Model::from_glb(bytes).unwrap_or_else(|why| panic!("{why}"));
        for face in model.order().as_chunks::<3>().0 {
            let [a, b, c] = face.map(|i| model.vertices()[i as usize]);
            let across = (b.at - a.at).cross(c.at - a.at);
            if across.length() < 1e-7 {
                continue;
            }
            let normals = a.normal + b.normal + c.normal;
            assert!(across.dot(normals) > 0.0, "inside out at {}", a.at);
        }
    }
}

/// One triangle, standing up.
const CORNERS: [[f32; 3]; 3] = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// A file of these parts of glTF's JSON besides one mesh, the triangle, in material 0.
fn file(parts: &str) -> Vec<u8> {
    let mut json = format!(
        r#"{{{parts},"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"material":0}}]}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}}],
        "bufferViews":[{{"byteLength":36}}],"buffers":[{{"byteLength":36}}]}}"#
    );
    while json.len() % 4 != 0 {
        json.push(' ');
    }
    let bin: &[u8] = bytemuck::cast_slice(&CORNERS);
    let word = |n: usize| (n as u32).to_le_bytes();
    let long = 12 + 8 + json.len() + 8 + bin.len();
    [
        b"glTF".as_slice(),
        &word(2),
        &word(long),
        &word(json.len()),
        b"JSON",
        json.as_bytes(),
        &word(bin.len()),
        b"BIN\0",
        bin,
    ]
    .concat()
}

/// What is left out of a triangle in this material.
fn missing(material: &str) -> Vec<&'static str> {
    let parts = format!(
        r#""nodes":[{{"mesh":0}}],"materials":[{material}],"textures":[{{"source":0}},{{}}],
        "images":[{{"bufferView":0}}]"#
    );
    let model = Model::from_glb(&file(&parts)).unwrap_or_else(|why| panic!("{why}"));
    model.left_out().to_vec()
}

#[test]
fn pictures_that_are_not_read_are_named() {
    let coloured = |slot: &str| {
        missing(&format!(
            r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{slot}}}}}"#
        ))
    };
    assert!(coloured(r#"{"index":0}"#).is_empty());
    assert!(coloured(r#"{"index":0,"texCoord":0}"#).is_empty());
    for (what, left) in [
        ("texCoord", coloured(r#"{"index":0,"texCoord":1}"#)),
        ("no source", coloured(r#"{"index":1}"#)),
        ("glow", missing(r#"{"emissiveTexture":{"index":0}}"#)),
        ("occlusion", missing(r#"{"occlusionTexture":{"index":0}}"#)),
    ] {
        assert_eq!(left.len(), 1, "{what}: {left:?}");
    }
}

#[test]
fn corners_at_no_place_are_an_error_whatever_follows() {
    // The triangle at no place, and a sound one deeper in the tree: it is read later.
    let vast = r#"{"scale":[1e20,1e20,1e20],"children":[1]},
        {"scale":[1e20,1e20,1e20],"children":[2]},{"scale":[1e20,1e20,1e20],"mesh":0}"#;
    let deep = r#"{"children":[4]},{"children":[5]},{"children":[6]},{"mesh":0}"#;
    let clip = r#""animations":[{"channels":[{"sampler":0,"target":{"node":6,"path":"translation"}}],
        "samplers":[{"input":1,"output":0}]}]"#;
    for more in ["", clip] {
        let nodes = format!(r#""nodes":[{vast},{deep}],"materials":[{{}}]"#);
        let parts = if more.is_empty() {
            nodes
        } else {
            format!("{nodes},{more}")
        };
        assert!(Model::from_glb(&file(&parts)).is_err(), "taken: {parts}");
    }
}

#[test]
fn a_file_of_too_much_json_is_not_even_parsed() {
    // As many bytes of nodes would take more than a gigabyte.
    let nodes = vec!["{}"; 6_000_000].join(",");
    let why = Model::from_glb(&file(&format!(r#""nodes":[{nodes}]"#))).err();
    assert_eq!(why.as_deref(), Some("the file's JSON is too large"));
}

#[test]
fn a_figure_still_moves_after_two_days() {
    const DAYS: f32 = 2.0 * 86_400.0;
    let model = figure();
    let walk = model.clip("walk").expect("walk");
    let step = 1.0 / 144.0;
    let mut pose = Pose::at(walk, 0.0);
    pose.step(&model, DAYS, 1.0);
    let (mut worst, mut still) = (0.0f32, 0);
    let mut before = rows_of(&model, &pose);
    for _ in 0..144 {
        pose.step(&model, step, 1.0);
        let now = rows_of(&model, &pose);
        let moved = apart(&before, &now);
        worst = worst.max(moved);
        still += u32::from(moved == 0.0);
        before = now;
    }
    assert!(
        still == 0 && worst < 0.1,
        "{still} frames still, jumps of {worst}"
    );
}
