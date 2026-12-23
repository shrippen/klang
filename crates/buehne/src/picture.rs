//! Pictures from outside in a scene: a sign with its words, a poster.

/// All pictures share this size; one that is smaller fills its upper left corner.
pub const SIDE: u32 = 1024;
/// How many a scene can hold.
pub const SLOTS: u32 = 4;

/// Straight RGBA in sRGB, row by row from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Picture {
    /// None when the numbers do not fit together or it is larger than `SIDE`.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let fits = (1..=SIDE).contains(&width) && (1..=SIDE).contains(&height);
        (fits && pixels.len() == (width * height * 4) as usize).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /// The part of the slot it fills, right and down.
    pub fn share(&self) -> [f32; 2] {
        [
            self.width as f32 / SIDE as f32,
            self.height as f32 / SIDE as f32,
        ]
    }
}
