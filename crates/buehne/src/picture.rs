//! Pictures from outside in a scene: covers, and words as their coverage. The engine sets no
//! type and knows no fonts: the app draws, `Picture` makes the drawing ready for the card
//! (on any thread, once), `Stage::picture` takes it under an id the scene names.
//!
//! ```text
//!  RGBA  ──► Picture::colour ──► small: 128², stretched, all sizes down to 1
//!                                fine:  as it is, up to 1024², 4 sizes (only for what is close)
//!  cover ──► Picture::ink    ──► up to 1024×128: coverage and distance to the letters' edge
//! ```
//!
//! In a shader (`kernel.wgsl`): `picture(id, uv)`, `ink(id, uv, grow)`, `ink_gap(id, uv)`.

mod field;
mod scale;

/// Ids run from 0 to below this; the app gives them out.
pub const IDS: u32 = 4096;
/// Widest and highest a source may be.
const MOST: u32 = 4096;
/// Side of the copy every colour picture has.
pub(crate) const SMALL: u32 = 128;
/// Side of the fine copy: a source up to this stays as it is.
pub(crate) const FINE: u32 = 1024;
/// Sizes the fine copy is kept in; farther away the small one serves.
pub(crate) const FINE_LEVELS: u32 = 4;
/// Room for letters.
pub(crate) const INK: [u32; 2] = [1024, 128];
/// Pixels of the fine copy written beyond the picture, its edge drawn out: what the card
/// reaches for past the edge at the coarsest size (slant: 8 texels of 8).
const MARGIN: u32 = 64;

/// One size of a picture.
#[derive(Clone, Debug)]
pub(crate) struct Level {
    pub size: [u32; 2],
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) enum Prepared {
    /// `fine` is empty when the picture has no fine place.
    Colour {
        small: Vec<Level>,
        fine: Vec<Level>,
    },
    Ink {
        levels: Vec<Level>,
    },
}

/// A picture ready for the card.
#[derive(Clone, Debug)]
pub struct Picture {
    pub(crate) data: Prepared,
    /// The part of its layer it fills, right and down (colour: of the fine one).
    pub(crate) share: [f32; 2],
}

/// Why `Stage::picture` took nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The id is not below `IDS`.
    BadId,
    /// No room for another: `Stage::forget` one.
    Full,
}

fn fits(width: u32, height: u32, bytes: usize, pixel: usize) -> bool {
    let side = 1..=MOST;
    side.contains(&width) && side.contains(&height) && bytes == (width * height) as usize * pixel
}

/// `size` shrunk, keeping its shape, until it fits into `room`.
fn within(size: [u32; 2], room: [u32; 2]) -> [u32; 2] {
    let by = (room[0] as f32 / size[0] as f32)
        .min(room[1] as f32 / size[1] as f32)
        .min(1.0);
    [0, 1].map(|i| ((size[i] as f32 * by).round() as u32).clamp(1, room[i]))
}

fn shares(size: [u32; 2], room: [u32; 2]) -> [f32; 2] {
    [0, 1].map(|i| size[i] as f32 / room[i] as f32)
}

impl Picture {
    /// From straight RGBA in sRGB, row by row from the top; alpha is not looked at. None when
    /// the numbers do not fit together or a side exceeds 4096.
    pub fn colour(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        if !fits(width, height, rgba.len(), 4) {
            return None;
        }
        let source = scale::Light::new([width, height], rgba);
        let size = within(source.size, [FINE; 2]);
        let kept = source.resized(size);

        // The margin is a multiple of the coarsest fine texel: the sizes halve exactly.
        let step = 1 << (FINE_LEVELS - 1);
        let region = size.map(|n| (n + MARGIN).next_multiple_of(step).min(FINE));
        Some(Self {
            data: Prepared::Colour {
                small: kept.resized([SMALL; 2]).levels(SMALL.ilog2() + 1),
                fine: kept.drawn_out(region).levels(FINE_LEVELS),
            },
            share: shares(size, [FINE; 2]),
        })
    }

    /// From one byte a pixel, 0 empty, 255 covered: letters, or any one-colour shape. The
    /// scene gives it colour, outline and glow; these reach at most 16 of its pixels and end
    /// at the picture's border, so leave a margin. None as for `colour`.
    pub fn ink(width: u32, height: u32, coverage: &[u8]) -> Option<Self> {
        if !fits(width, height, coverage.len(), 1) {
            return None;
        }
        let size = within([width, height], INK);
        let shrunk = scale::shrunk(coverage, [width, height], size);
        Some(Self {
            data: Prepared::Ink {
                levels: field::levels(&shrunk, size, INK),
            },
            share: shares(size, INK),
        })
    }
}

impl Prepared {
    /// What an upload of this moves.
    pub(crate) fn bytes(&self) -> usize {
        let sum = |levels: &[Level]| levels.iter().map(|l| l.bytes.len()).sum::<usize>();
        match self {
            Self::Colour { small, fine } => sum(small) + sum(fine),
            Self::Ink { levels } => sum(levels),
        }
    }

    /// Lets go of the fine copy.
    pub(crate) fn coarsen(&mut self) {
        if let Self::Colour { fine, .. } = self {
            *fine = Vec::new();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_takes_any_shape_up_to_the_most() {
        let of = |w: u32, h: u32| Picture::colour(w, h, &vec![0; (w * h * 4) as usize]);
        assert!(of(1, 1).is_some() && of(MOST, 1).is_some());
        assert!(of(MOST + 1, 1).is_none());
        assert!(Picture::colour(2, 2, &[0; 15]).is_none());
        assert!(Picture::ink(0, 1, &[]).is_none());
        assert_eq!(within([2048, 512], [FINE; 2]), [1024, 256]);
        assert_eq!(within([200, 30], INK), [200, 30]);
    }
}
