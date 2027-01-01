//! A camera's picture, and square pieces of it as the models take them.

/// Bytes of two pixels: Y, U, Y, V.
const PAIR: usize = 4;
/// Samples per side averaged for one pixel of a piece, at most: enough against flicker.
const MOST_SAMPLES: usize = 4;
/// Brightness and colour of black, what lies outside the picture.
const BLACK: [f32; 3] = [16.0, 128.0, 128.0];

/// A picture in YUYV, borrowed from the camera: it is never copied.
#[derive(Clone, Copy)]
pub(super) struct Picture<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) width: usize,
    pub(super) height: usize,
    /// Bytes per row.
    pub(super) stride: usize,
}

/// A square piece of a picture, in its pixels (+x right, +y down), maybe turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Piece {
    pub(super) centre: [f32; 2],
    pub(super) side: f32,
    /// Clockwise, in radians.
    pub(super) angle: f32,
}

impl Piece {
    /// Where the piece's point `at` (0 to 1 each way) lies in the picture.
    pub(super) fn point(&self, at: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let [x, y] = at.map(|part| (part - 0.5) * self.side);
        [
            self.centre[0] + x * cos - y * sin,
            self.centre[1] + x * sin + y * cos,
        ]
    }
}

impl Picture<'_> {
    /// The whole picture as a square piece, black where it is not as high as wide.
    pub(super) fn whole(&self) -> Piece {
        Piece {
            centre: [self.width as f32 / 2.0, self.height as f32 / 2.0],
            side: self.width.max(self.height) as f32,
            angle: 0.0,
        }
    }

    /// `piece` in `size` × `size` pixels of red, green and blue, each from 0 to 1, into `out`.
    pub(super) fn cut(&self, piece: Piece, size: usize, out: &mut Vec<f32>) {
        out.clear();
        let samples = ((piece.side / size as f32) as usize).clamp(1, MOST_SAMPLES);
        let fine = (size * samples) as f32;
        for row in 0..size {
            for column in 0..size {
                let mut sum = [0.0; 3];
                for sample in 0..samples * samples {
                    let at = |pixel: usize, sample: usize| {
                        ((pixel * samples + sample) as f32 + 0.5) / fine
                    };
                    let spot = [at(column, sample % samples), at(row, sample / samples)];
                    let seen = self.blend(piece.point(spot));
                    sum.iter_mut()
                        .zip(seen)
                        .for_each(|(sum, part)| *sum += part);
                }
                out.extend(rgb(sum.map(|part| part / (samples * samples) as f32)));
            }
        }
    }

    /// Brightness and colour between the four pixels around `at`.
    fn blend(&self, at: [f32; 2]) -> [f32; 3] {
        let [x, y] = at.map(|part| part - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (right_share, low_share) = (x - left, y - top);
        let mut seen = [0.0; 3];
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let share = |part: f32, on: f32| if on == 1.0 { part } else { 1.0 - part };
            let weight = share(right_share, dx) * share(low_share, dy);
            let pixel = self.pixel(left + dx, top + dy);
            seen.iter_mut()
                .zip(pixel)
                .for_each(|(seen, part)| *seen += part * weight);
        }
        seen
    }

    fn pixel(&self, x: f32, y: f32) -> [f32; 3] {
        if x < 0.0 || y < 0.0 || x >= self.width as f32 || y >= self.height as f32 {
            return BLACK;
        }
        let (x, y) = (x as usize, y as usize);
        let pair = y * self.stride + x / 2 * PAIR;
        let Some(pair) = self.bytes.get(pair..pair + PAIR) else {
            return BLACK;
        };
        [pair[x % 2 * 2], pair[1], pair[3]].map(f32::from)
    }
}

/// BT.601 in its narrow range, as webcams send it.
fn rgb([y, u, v]: [f32; 3]) -> [f32; 3] {
    let y = (y - 16.0) * 1.164;
    let (u, v) = (u - 128.0, v - 128.0);
    [y + 1.596 * v, y - 0.392 * u - 0.813 * v, y + 2.017 * u]
        .map(|part| (part / 255.0).clamp(0.0, 1.0))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Red, green and blue as a camera would send them.
    pub(in crate::webcam) fn yuyv(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
        let pixel = |x: usize, y: usize| {
            let at = (y * width + x) * 3;
            let [r, g, b] = [rgb[at], rgb[at + 1], rgb[at + 2]].map(f32::from);
            [
                16.0 + 0.257 * r + 0.504 * g + 0.098 * b,
                128.0 - 0.148 * r - 0.291 * g + 0.439 * b,
                128.0 + 0.439 * r - 0.368 * g - 0.071 * b,
            ]
        };
        let mut bytes = Vec::with_capacity(width * height * 2);
        for y in 0..height {
            for x in (0..width).step_by(2) {
                let (a, b) = (pixel(x, y), pixel(x + 1, y));
                let between = |part: usize| ((a[part] + b[part]) / 2.0).round() as u8;
                bytes.extend([
                    a[0].round() as u8,
                    between(1),
                    b[0].round() as u8,
                    between(2),
                ]);
            }
        }
        bytes
    }

    /// Red on the left half, blue on the right.
    fn halves() -> Vec<u8> {
        let rows = (0..4 * 8).flat_map(|at| match at % 8 < 4 {
            true => [255, 0, 0],
            false => [0, 0, 255],
        });
        yuyv(8, 4, &rows.collect::<Vec<u8>>())
    }

    fn cut(piece: Piece) -> Vec<[f32; 3]> {
        let bytes = halves();
        let picture = Picture {
            bytes: &bytes,
            width: 8,
            height: 4,
            stride: 16,
        };
        let mut out = Vec::new();
        picture.cut(piece, 2, &mut out);
        out.as_chunks::<3>().0.to_vec()
    }

    fn is(pixel: [f32; 3], colour: [f32; 3]) -> bool {
        pixel.iter().zip(colour).all(|(a, b)| (a - b).abs() < 0.03)
    }

    #[test]
    fn a_piece_shows_the_colours_in_their_place() {
        let piece = Piece {
            centre: [4.0, 2.0],
            side: 4.0,
            angle: 0.0,
        };
        let [a, b, c, d] = cut(piece)[..] else {
            panic!("four pixels");
        };
        assert!(is(a, [1.0, 0.0, 0.0]) && is(c, [1.0, 0.0, 0.0]), "{a:?}");
        assert!(is(b, [0.0, 0.0, 1.0]) && is(d, [0.0, 0.0, 1.0]), "{b:?}");
    }

    #[test]
    fn a_turned_piece_stands_upright() {
        // A quarter turn clockwise: its left edge is the picture's top, its top the right.
        let piece = Piece {
            centre: [4.0, 2.0],
            side: 4.0,
            angle: std::f32::consts::FRAC_PI_2,
        };
        let [a, b, c, d] = cut(piece)[..] else {
            panic!("four pixels");
        };
        assert!(is(a, [0.0, 0.0, 1.0]) && is(b, [0.0, 0.0, 1.0]), "{a:?}");
        assert!(is(c, [1.0, 0.0, 0.0]) && is(d, [1.0, 0.0, 0.0]), "{c:?}");
    }

    #[test]
    fn outside_the_picture_is_black() {
        let piece = Piece {
            centre: [4.0, 20.0],
            side: 4.0,
            angle: 0.0,
        };
        assert!(cut(piece).iter().all(|pixel| is(*pixel, [0.0; 3])));
    }
}
