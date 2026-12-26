//! Triangles in boxes in boxes: a ray tries the few near its way, not all of a mesh. It knows
//! no rule of hitting: whoever asks brings their own (`open.rs`, `pick.rs`).
//!
//! ```text
//!  [        all        ]   a box is halved along its longest side until it holds FEW;
//!  [  half  ][  half   ]   a ray opens only the boxes it enters before what it has met
//! ```

use glam::Vec3A;

/// Triangles in a box that is not cut any further.
const FEW: usize = 6;
/// Boxes still to look at: one more than the tree is deep, and halving keeps it below this.
const DEEPEST: usize = 64;

#[cfg(test)]
thread_local!(static TRIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// A box of the tree: its triangles, or else the two boxes it holds.
struct Knot {
    low: Vec3A,
    high: Vec3A,
    from: usize,
    /// 0: the boxes at `from` and `from + 1`.
    count: usize,
}

pub(crate) struct Tree {
    /// Three corners each, in the order of the boxes.
    triangles: Vec<[Vec3A; 3]>,
    knots: Vec<Knot>,
}

/// Triangles this thread's rays have tried so far.
#[cfg(test)]
pub(crate) fn tried() -> usize {
    TRIED.get()
}

fn bounds(triangle: &[Vec3A; 3]) -> [Vec3A; 2] {
    let [a, b, c] = *triangle;
    [a.min(b).min(c), a.max(b).max(c)]
}

fn middle(triangle: &[Vec3A; 3]) -> Vec3A {
    let [a, b, c] = *triangle;
    (a + b + c) / 3.0
}

impl Tree {
    /// `pad`: how much larger every box is than what it holds, for a rule that also counts
    /// hits just off a triangle.
    pub(crate) fn new(triangles: Vec<[Vec3A; 3]>, pad: f32) -> Self {
        let mut tree = Self {
            knots: vec![Knot {
                low: Vec3A::ZERO,
                high: Vec3A::ZERO,
                from: 0,
                count: triangles.len(),
            }],
            triangles,
        };
        let mut next = 0;
        while next < tree.knots.len() {
            tree.cut(next, pad);
            next += 1;
        }
        tree
    }

    /// Fits a box around its triangles and halves it, if they are many.
    fn cut(&mut self, knot: usize, pad: f32) {
        let (from, count) = (self.knots[knot].from, self.knots[knot].count);
        let own = &mut self.triangles[from..from + count];
        let (mut low, mut high) = (Vec3A::MAX, Vec3A::MIN);
        for triangle in own.iter() {
            let [l, h] = bounds(triangle);
            (low, high) = (low.min(l), high.max(h));
        }
        self.knots[knot].low = low - Vec3A::splat(pad);
        self.knots[knot].high = high + Vec3A::splat(pad);
        if count <= FEW {
            return;
        }

        let axis = (high - low).max_position();
        let half = count / 2;
        own.select_nth_unstable_by(half, |a, b| middle(a)[axis].total_cmp(&middle(b)[axis]));
        let first = self.knots.len();
        for (from, count) in [(from, half), (from + half, count - half)] {
            self.knots.push(Knot {
                low,
                high,
                from,
                count,
            });
        }
        self.knots[knot].from = first;
        self.knots[knot].count = 0;
    }

    /// The nearest triangle before `limit` that `met` finds on the ray: how far, and which.
    /// `met` says how far along `way` a triangle is hit, if at all.
    pub(crate) fn nearest(
        &self,
        from: Vec3A,
        way: Vec3A,
        limit: f32,
        met: impl Fn(&[Vec3A; 3]) -> Option<f32>,
    ) -> Option<(f32, [Vec3A; 3])> {
        if self.triangles.is_empty() {
            return None;
        }
        let per = way.recip();
        // Where the ray enters a box, if it does.
        let entry = |i: usize| {
            let knot = &self.knots[i];
            let (a, b) = ((knot.low - from) * per, (knot.high - from) * per);
            let enter = a.min(b).max_element().max(0.0);
            (enter <= a.max(b).min_element()).then_some((enter, i))
        };

        let mut left = [(0.0, 0); DEEPEST];
        let mut waiting = 0;
        // A lone box is not asked: trying its few is as cheap.
        let root = if self.knots[0].count == 0 {
            entry(0)
        } else {
            Some((0.0, 0))
        };
        if let Some(root) = root {
            left[0] = root;
            waiting = 1;
        }

        let mut limit = limit;
        let mut best = None;
        while waiting > 0 {
            waiting -= 1;
            let (enter, i) = left[waiting];
            if enter >= limit {
                continue;
            }
            let knot = &self.knots[i];
            if knot.count == 0 {
                // The nearer one on top: what it holds may spare the other.
                let mut both = [entry(knot.from), entry(knot.from + 1)];
                if let [Some(one), Some(two)] = both
                    && one.0 < two.0
                {
                    both.swap(0, 1);
                }
                for next in both.into_iter().flatten() {
                    left[waiting] = next;
                    waiting += 1;
                }
                continue;
            }
            for triangle in &self.triangles[knot.from..knot.from + knot.count] {
                #[cfg(test)]
                TRIED.set(TRIED.get() + 1);
                if let Some(far) = met(triangle).filter(|far| *far < limit) {
                    limit = far;
                    best = Some((far, *triangle));
                }
            }
        }
        best
    }
}
