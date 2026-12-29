//! The tempo: off unless the settings offer it, normal under a mode and on the radio.

use klang_navidrome::InternetRadio;

use super::{CROSSFADE_S, Run, tuned};
use crate::core::{Effect, Input, Tempo, Tuning};
use crate::settings::Loudness;

fn told(effects: &[Effect]) -> Vec<u16> {
    let tempos = effects.iter().filter_map(|effect| match effect {
        Effect::Tempo(tempo) => Some(tempo.percent()),
        _ => None,
    });
    tempos.collect()
}

/// The setting that offers the tempo.
enum Button {
    Shown,
    Hidden,
}

/// The tuning with the setting as `button` says.
fn tuning(button: Button) -> Tuning {
    Tuning {
        tempo_button: matches!(button, Button::Shown),
        ..tuned(Loudness::Off, CROSSFADE_S)
    }
}

fn button(button: Button) -> Input {
    Input::Settings(tuning(button))
}

fn set(run: &mut Run, percent: u16) -> Vec<u16> {
    told(&run.step(Input::Tempo(Tempo::of(percent))))
}

/// A song playing with the button on, at 125 %.
fn faster() -> Run {
    let mut run = Run::new();
    run.step(button(Button::Shown));
    run.playing("a");
    assert_eq!(set(&mut run, 125), [125]);
    run
}

#[test]
fn a_tempo_is_a_step_between_half_and_double() {
    for (asked, is) in [(0, 50), (49, 50), (102, 100), (103, 105), (201, 200)] {
        assert_eq!(Tempo::of(asked).percent(), is, "{asked}");
    }
    assert_eq!(Tempo::of_ratio(1.25).percent(), 125);
    assert_eq!(Tempo::of_ratio(f64::NAN).percent(), 50);
}

#[test]
fn without_the_button_the_tempo_stays_normal() {
    let mut run = Run::new();
    run.playing("a");
    assert_eq!(set(&mut run, 150), [0u16; 0]);
    assert_eq!(run.core.tempo(), None);
}

#[test]
fn the_tempo_stays_for_the_next_song() {
    let mut run = faster();
    run.playing("b");
    assert_eq!(run.core.tempo(), Some(Tempo::of(125)));
}

#[test]
fn switching_the_button_off_sets_it_back_for_good() {
    let mut run = faster();
    assert_eq!(told(&run.step(button(Button::Hidden))), [100]);
    assert_eq!(told(&run.step(button(Button::Shown))), [0u16; 0]);
    assert_eq!(run.core.tempo(), Some(Tempo::NORMAL));
}

#[test]
fn a_modes_scene_is_at_normal_tempo_and_the_songs_get_theirs_back() {
    let mut run = faster();
    let effects = run.step(Input::Scene {
        parts: Vec::new(),
        fade_s: 0.0,
    });
    assert_eq!(told(&effects), [100]);
    assert_eq!(run.core.tempo(), None);
    assert_eq!(set(&mut run, 150), [0u16; 0], "a mode's is not to change");

    let back = run.step(Input::ToQueue { fade_s: 0.0 });
    assert_eq!(told(&back), [125]);
}

#[test]
fn the_radio_is_at_normal_tempo() {
    let mut run = faster();
    let radio = InternetRadio {
        id: "r".into(),
        ..InternetRadio::default()
    };
    let effects = run.step(Input::Live(radio, crate::RadioOrigin::Server));
    assert_eq!(told(&effects), [100]);
    assert_eq!(run.core.tempo(), None);
}
