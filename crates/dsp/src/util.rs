//! Small helpers shared by the stages: parameter glides and sample delays.

/// How long a parameter change takes to settle.
const GLIDE_SECONDS: f32 = 0.02;

/// Frames a glide takes at `rate`.
pub fn glide_frames(rate: u32) -> usize {
    (rate as f32 * GLIDE_SECONDS) as usize
}

/// A value that moves linearly to its target, so parameter changes do not click.
pub struct Glide {
    cur: f32,
    target: f32,
    step: f32,
    left: usize,
}

impl Glide {
    pub fn new(value: f32) -> Glide {
        Glide {
            cur: value,
            target: value,
            step: 0.0,
            left: 0,
        }
    }

    /// Aims at `target`, reaching it after `frames` calls of `next`.
    pub fn set(&mut self, target: f32, frames: usize) {
        if target == self.target {
            return;
        }
        self.target = target;
        if frames == 0 {
            self.cur = target;
            self.left = 0;
            return;
        }
        self.step = (target - self.cur) / frames as f32;
        self.left = frames;
    }

    /// The value for the next frame.
    pub fn next(&mut self) -> f32 {
        if self.left == 0 {
            return self.cur;
        }
        self.left -= 1;
        match self.left {
            0 => self.cur = self.target,
            _ => self.cur += self.step,
        }
        self.cur
    }

    pub fn value(&self) -> f32 {
        self.cur
    }

    /// At the target and standing still.
    pub fn settled(&self) -> bool {
        self.left == 0
    }
}

/// A mono delay of up to a fixed number of frames.
pub struct Delay {
    buf: Vec<f32>,
    pos: usize,
    len: usize,
}

impl Delay {
    pub fn new(max_len: usize) -> Delay {
        Delay {
            buf: vec![0.0; max_len + 1],
            pos: 0,
            len: 0,
        }
    }

    /// Sets the delay in frames, clamped to the maximum.
    pub fn set_len(&mut self, len: usize) {
        self.len = len.min(self.buf.len() - 1);
    }

    /// Takes a sample, gives back the one from `len` frames ago.
    pub fn push(&mut self, x: f32) -> f32 {
        let cap = self.buf.len();
        self.buf[self.pos] = x;
        let out = self.buf[(self.pos + cap - self.len) % cap];
        self.pos = (self.pos + 1) % cap;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_reaches_target() {
        let mut g = Glide::new(0.0);
        g.set(1.0, 4);
        let seen: Vec<f32> = (0..5).map(|_| g.next()).collect();
        assert_eq!(seen, [0.25, 0.5, 0.75, 1.0, 1.0]);
        assert!(g.settled());
    }

    #[test]
    fn delay_shifts_by_len() {
        let mut d = Delay::new(8);
        d.set_len(3);
        let out: Vec<f32> = [1.0, 2.0, 3.0, 4.0, 5.0]
            .iter()
            .map(|x| d.push(*x))
            .collect();
        assert_eq!(out, [0.0, 0.0, 0.0, 1.0, 2.0]);
    }
}
