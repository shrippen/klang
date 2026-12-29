//! The map the globe ships, made by `tools/globe-map.py` (Natural Earth, public domain;
//! the format is told there). The build refuses files of another shape.

use glam::{Vec3, vec3};

use crate::picture::Picture;

/// Faces of the cube round the earth, and the picture ids they are: 0 to 5.
pub(super) const FACES: usize = 6;
/// The way to the middle of each face (x, y up, z), in the order of the ids.
pub(super) const FACE_WAYS: [Vec3; FACES] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];
/// Pixels to each side of a face.
const SIDE: u32 = 1024;
/// Pixels of a face its distances to the coast reach.
pub(super) const REACH: f32 = 16.0;

const MAGIC: [u8; 4] = *b"KLN1";
/// Bytes before the first line: magic, lines, points.
const HEAD: usize = 12;
/// Bytes of a line's length, and of a point.
const COUNT: usize = 4;
const POINT: usize = 6;
/// A coordinate of 1 as written.
const ONE: f32 = i16::MAX as f32;
/// Bytes of a PNG up to the end of its header: signature, IHDR.
const PNG_HEAD: usize = 29;

const FILES: [&[u8]; FACES] = [
    include_bytes!("../../data/globe/face0.png"),
    include_bytes!("../../data/globe/face1.png"),
    include_bytes!("../../data/globe/face2.png"),
    include_bytes!("../../data/globe/face3.png"),
    include_bytes!("../../data/globe/face4.png"),
    include_bytes!("../../data/globe/face5.png"),
];
const COASTS: &[u8] = include_bytes!("../../data/globe/coasts.bin");
const BORDERS: &[u8] = include_bytes!("../../data/globe/borders.bin");

const fn number(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Whether the file is what its head says, and nothing more.
const fn sound_lines(bytes: &[u8]) -> bool {
    if bytes.len() < HEAD {
        return false;
    }
    let mut i = 0;
    while i < MAGIC.len() {
        if bytes[i] != MAGIC[i] {
            return false;
        }
        i += 1;
    }
    let (lines, points) = (number(bytes, 4), number(bytes, 8));
    let (mut at, mut line, mut seen) = (HEAD, 0, 0);
    while line < lines {
        if at + COUNT > bytes.len() {
            return false;
        }
        let long = number(bytes, at);
        at += COUNT + long as usize * POINT;
        seen += long;
        line += 1;
    }
    at == bytes.len() && seen == points
}

/// Whether the file is a PNG of a face: `SIDE` square, 8 bits, gray with alpha.
const fn sound_face(bytes: &[u8]) -> bool {
    if bytes.len() < PNG_HEAD || bytes[0] != 0x89 || bytes[1] != b'P' {
        return false;
    }
    let wide = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let high = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    wide == SIDE && high == SIDE && bytes[24] == 8 && bytes[25] == 4
}

const _: () = assert!(sound_lines(COASTS) && sound_lines(BORDERS));
const _: () = {
    let mut i = 0;
    while i < FACES {
        assert!(sound_face(FILES[i]));
        i += 1;
    }
};

/// The lines of a file, as points on the unit ball.
fn lines(bytes: &[u8]) -> Vec<Vec<Vec3>> {
    let mut at = HEAD;
    let mut out = Vec::with_capacity(number(bytes, 4) as usize);
    for _ in 0..number(bytes, 4) {
        let long = number(bytes, at) as usize;
        at += COUNT;
        let points = bytes[at..at + long * POINT].as_chunks::<POINT>().0;
        let v = |p: &[u8; POINT], i: usize| f32::from(i16::from_le_bytes([p[i], p[i + 1]])) / ONE;
        let line = points.iter().map(|p| vec3(v(p, 0), v(p, 2), v(p, 4)));
        out.push(line.collect());
        at += long * POINT;
    }
    out
}

pub(super) fn coasts() -> Vec<Vec<Vec3>> {
    lines(COASTS)
}

pub(super) fn borders() -> Vec<Vec<Vec3>> {
    lines(BORDERS)
}

/// A face as the shader reads it: distance in red, relief in green.
fn face(file: &[u8]) -> Picture {
    let decoder = png::Decoder::new(std::io::Cursor::new(file));
    let mut reader = decoder.read_info().expect("a shipped face");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a face that fits")];
    reader.next_frame(&mut pixels).expect("a shipped face");
    let rgba: Vec<u8> = pixels
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|&[far, high]| [far, high, 0, u8::MAX])
        .collect();
    Picture::colour(SIDE, SIDE, &rgba).expect("a face")
}

pub(super) fn faces() -> [Picture; FACES] {
    FILES.map(face)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_lies_on_the_ball_without_long_chords() {
        for lines in [coasts(), borders()] {
            assert!(lines.len() > 100);
            for line in lines {
                assert!(line.iter().all(|p| (p.length() - 1.0).abs() < 1e-3));
                // Half a degree, and the rounding of i16.
                let long = line.windows(2).map(|w| w[0].distance(w[1]));
                assert!(long.fold(0.0, f32::max) < 0.0089);
            }
        }
    }

    #[test]
    fn a_broken_file_is_not_sound() {
        assert!(sound_lines(COASTS));
        assert!(!sound_lines(&COASTS[..COASTS.len() - 1]));
        assert!(!sound_lines(b"KLN0\0\0\0\0\0\0\0\0"));
        assert!(!sound_face(&COASTS[..PNG_HEAD]));
    }
}
