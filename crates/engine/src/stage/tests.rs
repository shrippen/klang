//! The stage on its own: which sources hold a deck.

use super::*;
use crate::deck::Decoding;
use crate::testwav::{RATE, dir, tone_at};

fn stage() -> Stage {
    Stage::new(Opener {
        rate: RATE,
        decoding: Decoding::Inline,
    })
}

/// Renders `seconds` the way the mixer does, block by block.
fn play(stage: &mut Stage, seconds: f64) {
    const BLOCK: usize = 512;
    let mut out = vec![0.0; BLOCK * 2];
    let mut scratch = vec![0.0; BLOCK * 2];
    for _ in 0..(seconds * f64::from(RATE)) as usize / BLOCK {
        let mut done = 0;
        while done < BLOCK {
            stage.begin_due();
            let segment = stage.segment(BLOCK - done);
            stage.fill(
                &mut out[done * 2..(done + segment) * 2],
                &mut scratch[..segment * 2],
            );
            done += segment;
            stage.advance(segment);
        }
    }
}

#[test]
fn a_source_nobody_hears_gives_up_its_deck_and_takes_it_back() {
    let dir = dir("stagevirtual");
    let path = tone_at(&dir, "a", 4, 440.0);
    let track = crate::Track {
        id: "a".into(),
        path,
        gain_db: 0.0,
        length_s: None,
    };
    let mut stage = stage();
    let source = Source {
        gain: 1e-5,
        ending: Ending::Loop,
        ..Source::new("a", track)
    };

    stage.set(Scene {
        sources: vec![source.clone()],
        glide_s: 0.0,
    });
    play(&mut stage, 0.2);
    let quiet = stage.lives[0].is_virtual();
    stage.set(Scene {
        sources: vec![Source {
            gain: 1.0,
            ..source
        }],
        glide_s: 0.0,
    });
    play(&mut stage, 0.1);
    let heard = !stage.lives[0].is_virtual();
    let _ = std::fs::remove_dir_all(dir);

    assert!(quiet, "an inaudible source still decodes");
    assert!(heard, "a source raised again stays silent");
}
