use klang_dsp::settings::{Band, FilterKind};

use super::*;
use crate::deck::Decoding;
use crate::testalloc::allocations;

/// The render thread follows the head: a copy of the settings, with the EQ's bands, would
/// allocate there.
#[test]
fn following_a_head_allocates_nothing() {
    let mut config = Config::default();
    config.dsp.eq.enabled = true;
    config.dsp.eq.bands.push(Band {
        kind: FilterKind::Peak,
        hz: 440.0,
        gain_db: 6.0,
        q: 1.0,
    });
    let opener = Opener {
        rate: 48_000,
        decoding: Decoding::Inline,
    };
    let (events, _) = crossbeam_channel::unbounded();
    let mut mixer = Mixer::new(opener, Layout::Stereo, &config, events);

    let before = allocations();
    mixer.follow_head(Some(Head::default()));
    mixer.follow_head(None);
    let made = allocations() - before;
    assert_eq!(made, 0, "following a head allocated {made} times");
}
