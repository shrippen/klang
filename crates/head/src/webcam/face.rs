//! Finds one face in a picture and the points of it, with MediaPipe's two models.
//!
//! ```text
//!  no face yet: whole picture ─▶ detector ─▶ where, how tilted ─┐
//!  a face:      its last points ─────────────▶ where, how tilted ┴▶ piece ─▶ points ─▶ sure? keep
//! ```
//! The detector so runs only until a face is found.

use tract_onnx::prelude::*;

use super::picture::{Picture, Piece};
use super::pose::Point;

const DETECTOR: &[u8] = include_bytes!("../../models/face_detector.onnx");
const LANDMARKS: &[u8] = include_bytes!("../../models/face_landmarks_detector.onnx");

/// Pixels per side of what each model takes.
const DETECTOR_SIDE: usize = 128;
const LANDMARKS_SIDE: usize = 256;
/// The detector's answers lie on two grids: cells per side, answers per cell.
const GRIDS: [(usize, usize); 2] = [(16, 2), (8, 6)];
/// Numbers per answer: centre, size, then six points, the eyes first.
const ANSWER: usize = 16;
/// How sure either model must be, 0 to 1.
const SURE: f32 = 0.5;
/// How much more than the face the piece shows, as the models were trained.
const ROOM: f32 = 1.5;
/// A face turned far aside is often made out only in a tighter piece. The one that was sure
/// last stays; a second run in the same picture only when it first fails, so that a face
/// neither reads costs one run a picture. A rendered head turned by 54° is 0.04 sure in the
/// detector's piece, over 0.85 in one 15 % tighter.
const TIGHT: f32 = 0.85;
/// The outer corners of the eyes, of the person's right and left one.
const EYES: [usize; 2] = [33, 263];

type Model = Arc<TypedRunnableModel>;

pub(super) struct Faces {
    detector: Model,
    landmarks: Model,
    /// Where the face is expected in the next picture.
    expected: Option<Piece>,
    /// Which piece is asked: the one that was sure last, else by turns.
    tight: bool,
    /// The last answer was unsure.
    missed: bool,
    pixels: Vec<f32>,
    /// How sure the points model was of the last picture's face; 0 where none was asked.
    sure: f32,
    /// How often the points model ran.
    #[cfg(test)]
    asked: usize,
}

impl Faces {
    /// Takes about a quarter of a second.
    pub(super) fn new() -> Result<Faces, String> {
        Ok(Faces {
            detector: load(DETECTOR, DETECTOR_SIDE).map_err(|why| why.to_string())?,
            landmarks: load(LANDMARKS, LANDMARKS_SIDE).map_err(|why| why.to_string())?,
            expected: None,
            tight: false,
            missed: false,
            pixels: Vec::new(),
            sure: 0.0,
            #[cfg(test)]
            asked: 0,
        })
    }

    pub(super) fn sure(&self) -> f32 {
        self.sure
    }

    /// The points of the face in `picture`, in its pixels; none without one.
    pub(super) fn find(&mut self, picture: Picture) -> Result<Option<Vec<Point>>, String> {
        self.sure = 0.0;
        let piece = match self.expected.take() {
            Some(piece) => Some(piece),
            None => self.detect(picture).map_err(|why| why.to_string())?,
        };
        let Some(piece) = piece else {
            return Ok(None);
        };
        let points = self.trace(picture, piece).map_err(|why| why.to_string())?;
        self.expected = points.as_deref().and_then(around);
        Ok(points)
    }

    /// The largest face the detector is sure of: the person at the desk, not one behind.
    fn detect(&mut self, picture: Picture) -> TractResult<Option<Piece>> {
        let whole = picture.whole();
        picture.cut(whole, DETECTOR_SIDE, &mut self.pixels);
        // This model takes -1 to 1.
        self.pixels
            .iter_mut()
            .for_each(|part| *part = *part * 2.0 - 1.0);

        let answers = run(&self.detector, &self.pixels, DETECTOR_SIDE)?;
        let boxes = answers[0].to_plain_array_view::<f32>()?;
        let scores = answers[1].to_plain_array_view::<f32>()?;
        let sure = boxes
            .as_slice()
            .unwrap_or_default()
            .as_chunks::<ANSWER>()
            .0
            .iter()
            .zip(scores.iter())
            .zip(cells())
            .filter(|((_, score), _)| sigmoid(**score) >= SURE);
        let largest = sure.max_by(|((a, _), _), ((b, _), _)| a[2].total_cmp(&b[2]));

        Ok(largest.map(|((answer, _), cell)| {
            let part = |at: usize| answer[at] / DETECTOR_SIDE as f32;
            let point = |at: usize| whole.point([cell[0] + part(at), cell[1] + part(at + 1)]);
            Piece {
                centre: point(0),
                side: part(2).max(part(3)) * whole.side * ROOM,
                angle: tilt(point(4), point(6)),
            }
        }))
    }

    /// The points of the face in `piece`; none if there is none.
    fn trace(&mut self, picture: Picture, piece: Piece) -> TractResult<Option<Vec<Point>>> {
        let mut runs = if self.missed { 1 } else { 2 };
        while runs > 0 {
            runs -= 1;
            let side = piece.side * if self.tight { TIGHT } else { 1.0 };
            let (sure, points) = self.ask(picture, Piece { side, ..piece })?;
            self.sure = sure;
            self.missed = sure < SURE;
            if !self.missed {
                return Ok(Some(points));
            }
            self.tight = !self.tight;
        }
        Ok(None)
    }

    /// How sure the points model is of a face in `piece`, and the points it makes out.
    fn ask(&mut self, picture: Picture, piece: Piece) -> TractResult<(f32, Vec<Point>)> {
        #[cfg(test)]
        {
            self.asked += 1;
        }
        picture.cut(piece, LANDMARKS_SIDE, &mut self.pixels);
        let answers = run(&self.landmarks, &self.pixels, LANDMARKS_SIDE)?;
        let sure = answers[1].to_plain_array_view::<f32>()?;
        let sure = sure.iter().next().map_or(0.0, |sure| sigmoid(*sure));

        let points = answers[0].to_plain_array_view::<f32>()?;
        let scale = piece.side / LANDMARKS_SIDE as f32;
        let points = points.as_slice().unwrap_or_default().as_chunks::<3>().0;
        let points = points.iter().map(|[x, y, z]| {
            let [x, y] = piece.point([x, y].map(|part| part / LANDMARKS_SIDE as f32));
            [x, y, z * scale]
        });
        Ok((sure, points.collect()))
    }
}

fn load(bytes: &[u8], side: usize) -> TractResult<Model> {
    tract_onnx::onnx()
        .model_for_read(&mut &*bytes)?
        .with_input_fact(0, f32::fact([1, side, side, 3]).into())?
        .into_optimized()?
        .into_runnable()
}

fn run(model: &Model, pixels: &[f32], side: usize) -> TractResult<TVec<TValue>> {
    let input = Tensor::from_shape(&[1, side, side, 3], pixels)?;
    model.run(tvec!(input.into()))
}

/// The middle of each answer's cell, 0 to 1, in the order of the answers.
fn cells() -> impl Iterator<Item = [f32; 2]> {
    GRIDS.into_iter().flat_map(|(side, answers)| {
        (0..side * side * answers).map(move |at| {
            let cell = at / answers;
            [cell % side, cell / side].map(|part| (part as f32 + 0.5) / side as f32)
        })
    })
}

/// Where to look for the face of these points in the next picture.
fn around(points: &[Point]) -> Option<Piece> {
    let [right, left] = [points.get(EYES[0])?, points.get(EYES[1])?];
    let angle = tilt([right[0], right[1]], [left[0], left[1]]);
    // The box around the points as it stands on the tilted face.
    let (sin, cos) = angle.sin_cos();
    let mut low = [f32::INFINITY; 2];
    let mut high = [f32::NEG_INFINITY; 2];
    for [x, y, _] in points {
        for (axis, part) in [x * cos + y * sin, y * cos - x * sin]
            .into_iter()
            .enumerate()
        {
            low[axis] = low[axis].min(part);
            high[axis] = high[axis].max(part);
        }
    }

    let [x, y] = [0, 1].map(|axis| (low[axis] + high[axis]) / 2.0);
    let side = (high[0] - low[0]).max(high[1] - low[1]) * ROOM;
    let piece = Piece {
        centre: [x * cos - y * sin, x * sin + y * cos],
        side,
        angle,
    };
    (side.is_finite() && side > 1.0).then_some(piece)
}

/// How the line from the person's right eye to the left one is tilted, clockwise.
fn tilt(right: [f32; 2], left: [f32; 2]) -> f32 {
    (left[1] - right[1]).atan2(left[0] - right[0])
}

fn sigmoid(value: f32) -> f32 {
    1.0 / (1.0 + (-value).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn::tests::{degrees, near};
    use crate::webcam::picture::tests::yuyv;
    use crate::webcam::pose;

    const WIDTH: usize = 320;
    const HEIGHT: usize = 240;

    fn portrait() -> image::RgbImage {
        let bytes = include_bytes!("../../tests/face.jpg");
        image::load_from_memory(bytes).expect("a picture").to_rgb8()
    }

    /// Whoever exchanges a model has to say so in the list of sums as well.
    #[test]
    fn the_models_are_the_ones_listed() {
        use sha2::{Digest, Sha256};

        let listed = include_str!("../../models/SHA256SUMS");
        let models = [
            ("face_detector.onnx", DETECTOR),
            ("face_landmarks_detector.onnx", LANDMARKS),
        ];
        let sums = models.map(|(name, bytes)| {
            let sum = Sha256::digest(bytes);
            let sum: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{sum}  {name}\n")
        });
        assert_eq!(sums.concat(), listed);
    }

    /// A rendered head, turned by 54°: the piece around it has to be tighter than usual.
    #[test]
    fn a_face_far_aside_is_still_found() {
        let bytes = include_bytes!("../../tests/aside.jpg");
        let picture = image::load_from_memory(bytes).expect("a picture").to_rgb8();
        let [yaw, ..] = read(&picture).expect("a face");
        assert!(yaw.abs() > 30.0, "{yaw}");
    }

    /// One run a picture, and one more only where the piece changes: two every time would miss the
    /// camera's pace where the face is hard to make out.
    #[test]
    fn the_points_model_runs_once_a_picture() {
        let bytes = include_bytes!("../../tests/aside.jpg");
        let picture = image::load_from_memory(bytes).expect("a picture").to_rgb8();
        let bytes = yuyv(WIDTH, HEIGHT, picture.as_raw());
        let mut faces = Faces::new().expect("the models load");
        for _ in 0..20 {
            faces.find(shown(&bytes)).expect("the models run");
        }
        assert!(faces.asked <= 22, "{} runs for 20 pictures", faces.asked);
    }

    fn shown(bytes: &[u8]) -> Picture<'_> {
        Picture {
            bytes,
            width: WIDTH,
            height: HEIGHT,
            stride: WIDTH * 2,
        }
    }

    /// Yaw, pitch and roll in degrees as read after three pictures: found, then followed.
    fn read(picture: &image::RgbImage) -> Option<[f32; 3]> {
        let bytes = yuyv(WIDTH, HEIGHT, picture.as_raw());
        let picture = shown(&bytes);
        let mut faces = Faces::new().expect("the models load");
        let mut points = None;
        for _ in 0..3 {
            points = faces.find(picture).expect("the models run");
        }
        let turn = pose::of(&points?, WIDTH, HEIGHT)?.turn;
        Some(degrees(turn.head()))
    }

    /// MediaPipe itself reads the portrait as turned by 1° to its left, 7° down and 4° to the
    /// left shoulder. The face stands left of the picture's middle and so turns 7° less to its
    /// right than it seems to.
    #[test]
    fn a_portrait_is_read_as_mediapipe_reads_it() {
        let read = read(&portrait()).expect("a face");
        assert!(near(read, [-7.0, -9.0, -3.5], 3.0), "{read:?}");
    }

    #[test]
    fn a_mirrored_face_is_turned_the_other_way() {
        let [yaw, pitch, roll] = read(&portrait()).expect("a face");
        let mirrored = image::imageops::flip_horizontal(&portrait());
        let mirrored = read(&mirrored).expect("a face");
        assert!(near(mirrored, [-yaw, pitch, -roll], 2.0), "{mirrored:?}");
    }

    #[test]
    fn a_picture_without_a_face_has_none() {
        assert_eq!(read(&image::RgbImage::new(320, 240)), None);
        let stripes = image::RgbImage::from_fn(320, 240, |x, y| image::Rgb([(x * y) as u8; 3]));
        assert_eq!(read(&stripes), None);
    }

    /// The face leaves: the points model sees it, and the detector looks for the next one.
    #[test]
    fn a_face_that_left_is_not_followed_on() {
        let mut faces = Faces::new().expect("the models load");
        let mut find = |picture: &image::RgbImage| {
            let bytes = yuyv(WIDTH, HEIGHT, picture.as_raw());
            faces.find(shown(&bytes)).expect("the models run").is_some()
        };
        let (portrait, empty) = (portrait(), image::RgbImage::new(320, 240));
        assert_eq!(
            [&portrait, &empty, &empty, &portrait].map(&mut find),
            [true, false, false, true]
        );
    }
}
