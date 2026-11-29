//! Two tracks at once with a ratio the caller moves freely, e.g. walking past two open
//! windows. Both loop; nothing ends on its own.
//!
//! ```text
//!  ratio 0 ── only A ── 0.5 both at -3 dB ── 1 ── only B      (equal power)
//! ```

use klang_dsp::db;

use crate::deck::Deck;

/// Share of the gap to the wanted ratio closed per frame: about 50 ms to settle, so a
/// dragged ratio does not crackle.
const SLEW: f32 = 0.0005;

pub(crate) struct Blend {
    pub(crate) a: Deck,
    pub(crate) b: Deck,
    target: f32,
    /// The ratio heard now, gliding toward `target`.
    now: f32,
    rate: u32,
}

impl Blend {
    pub(crate) fn new(a: Deck, b: Deck, ratio: f32, now: f32, rate: u32) -> Blend {
        Blend {
            a,
            b,
            target: ratio.clamp(0.0, 1.0),
            now: now.clamp(0.0, 1.0),
            rate,
        }
    }

    /// The ratio heard now from A's side; for keeping it when the pair is turned around.
    pub(crate) fn heard(&self) -> f32 {
        self.now
    }

    /// The deck heard more.
    pub(crate) fn louder(&self) -> &Deck {
        if self.now < 0.5 { &self.a } else { &self.b }
    }

    /// Mixes both decks into `out` (interleaved stereo), using the scratch buffers.
    pub(crate) fn fill(&mut self, out: &mut [f32], buf_a: &mut [f32], buf_b: &mut [f32]) {
        restart_if_over(&mut self.a, self.rate);
        restart_if_over(&mut self.b, self.rate);
        buf_a.fill(0.0);
        buf_b.fill(0.0);
        self.a.read(1.0, buf_a);
        self.b.read(1.0, buf_b);

        let (gain_a, gain_b) = (db(self.a.track.gain_db), db(self.b.track.gain_db));
        let frames = out.as_chunks_mut::<2>().0.iter_mut();
        let decks = buf_a
            .as_chunks::<2>()
            .0
            .iter()
            .zip(buf_b.as_chunks::<2>().0);
        for (frame, (x, y)) in frames.zip(decks) {
            self.now += (self.target - self.now) * SLEW;
            let angle = self.now * std::f32::consts::FRAC_PI_2;
            let (wa, wb) = (angle.cos() * gain_a, angle.sin() * gain_b);
            frame[0] = x[0] * wa + y[0] * wb;
            frame[1] = x[1] * wa + y[1] * wb;
        }
    }
}

/// A track at its end starts again: a house keeps playing while you stand in front of it.
fn restart_if_over(deck: &mut Deck, rate: u32) {
    if deck.finished() {
        *deck = Deck::open(deck.track.clone(), rate, 0.0);
    }
}
