//! The ear against made-up music: bands for kick, hi-hat, pad, noise and a build with a drop.

use super::*;

const FPS: f32 = 60.0;
/// How often the player tells levels: one analysis window of 1024 frames at 48 kHz.
const TOLD: f32 = 46.875;
const KICK: std::ops::Range<usize> = 1..8;
const PAD: std::ops::Range<usize> = 10..19;
const ROLL: std::ops::Range<usize> = 12..21;
const HAT: std::ops::Range<usize> = 25..32;

type Tune = fn(f32) -> [f32; BANDS];

fn put(bands: &mut [f32; BANDS], range: std::ops::Range<usize>, much: f32) {
    for band in &mut bands[range] {
        *band = band.max(much);
    }
}

/// How loud a hit still is, `rate` hits a second, `fall` seconds to fade.
fn hit(time: f32, rate: f32, fall: f32) -> f32 {
    (-(time * rate).fract() / rate / fall).exp()
}

fn kick(time: f32) -> [f32; BANDS] {
    let mut bands = [0.0; BANDS];
    put(&mut bands, KICK, 0.85 * hit(time, 2.0, 0.08));
    bands
}

fn hat(time: f32) -> [f32; BANDS] {
    let mut bands = [0.0; BANDS];
    put(&mut bands, HAT, 0.6 * hit(time, 4.0, 0.03));
    bands
}

fn pad(_: f32) -> [f32; BANDS] {
    let mut bands = [0.0; BANDS];
    put(&mut bands, PAD, 0.6);
    bands
}

/// Even over all bands, a little different in every window.
fn noise(time: f32) -> [f32; BANDS] {
    let window = (time * TOLD).round();
    std::array::from_fn(|i| 0.55 + 0.05 * (window * 12.9 + i as f32 * 78.2).sin())
}

/// Music fills the whole spectrum: a floor under kick, pad and hat.
fn groove(time: f32) -> [f32; BANDS] {
    let mut bands = [FLOOR; BANDS];
    put(&mut bands, KICK, 0.85 * hit(time, 2.0, 0.08));
    put(&mut bands, PAD, 0.45);
    put(&mut bands, HAT, 0.5 * hit(time, 4.0, 0.08));
    bands
}

const FLOOR: f32 = 0.25;
const BUILD_FROM: f32 = 10.0;
const DROP_AT: f32 = 20.0;

/// A groove, then ten seconds without kick (a riser and an ever faster roll), then all.
fn rise(time: f32) -> [f32; BANDS] {
    if !(BUILD_FROM..DROP_AT).contains(&time) {
        return groove(time);
    }
    let share = (time - BUILD_FROM) / (DROP_AT - BUILD_FROM);
    let mut bands = [FLOOR; BANDS];
    put(&mut bands, PAD, 0.45);
    put(&mut bands, 22..32, 0.1 + 0.6 * share);
    let rate = 2.0 * 2f32.powf((share * 3.0).floor());
    put(&mut bands, ROLL, 0.7 * hit(time, rate, 0.07));
    bands
}

fn heard(bands: [f32; BANDS]) -> Heard {
    let mean = |r: std::ops::Range<usize>| bands[r.clone()].iter().sum::<f32>() / r.len() as f32;
    Heard {
        level: mean(0..BANDS),
        low: mean(0..9),
        mid: mean(9..22),
        high: mean(22..BANDS),
        beats: 0,
        bands,
        running: true,
    }
}

/// What the player tells of the analysis window ending at `time`: the loudest within it,
/// so a hit shorter than a frame is not missed.
fn window(tune: Tune, time: f32) -> [f32; BANDS] {
    let mut most = [0.0_f32; BANDS];
    for part in 0..8 {
        let at = (time - part as f32 / (8.0 * TOLD)).max(0.0);
        for (most, now) in most.iter_mut().zip(tune(at)) {
            *most = most.max(now);
        }
    }
    most
}

/// Plays `tune` from `from` to `to` seconds at `fps`; `seen` looks after every frame.
fn play(ear: &mut Ear, tune: Tune, span: (f32, f32), fps: f32, mut seen: impl FnMut(f32, &Sound)) {
    let frames = ((span.1 - span.0) * fps).round() as u32;
    for i in 0..frames {
        let time = span.0 + i as f32 / fps;
        let told = (time * TOLD).floor() / TOLD;
        ear.hear(&heard(window(tune, told)), 1.0 / fps);
        seen(time, &ear.sound);
    }
}

/// The strongest onset per range after the first second.
fn strongest(tune: Tune) -> [f32; 3] {
    let mut most = [0.0_f32; 3];
    play(&mut Ear::default(), tune, (0.0, 8.0), FPS, |time, sound| {
        if time < 2.0 {
            return;
        }
        for (most, now) in most.iter_mut().zip(sound.onset) {
            *most = most.max(now);
        }
    });
    most
}

#[test]
fn a_kick_hits_low_only() {
    let [low, mid, high] = strongest(kick);
    assert!(
        low > 0.8 && mid < 0.001 && high < 0.001,
        "{low} {mid} {high}"
    );
}

#[test]
fn a_hat_hits_high_only() {
    let [low, mid, high] = strongest(hat);
    assert!(
        high > 0.8 && low < 0.001 && mid < 0.001,
        "{low} {mid} {high}"
    );
}

#[test]
fn a_held_pad_or_steady_noise_hits_nothing() {
    // What is left is the fading of the start.
    for tune in [pad as Tune, noise] {
        let most = strongest(tune);
        assert!(most.iter().all(|&v| v < 0.001), "{most:?}");
    }
}

#[test]
fn an_onset_jumps_and_fades() {
    let mut seen = Vec::new();
    play(&mut Ear::default(), kick, (0.0, 4.5), FPS, |time, sound| {
        if (4.0..4.45).contains(&time) {
            seen.push(sound.onset[0]);
        }
    });
    assert!(seen[2] > 0.7 && *seen.last().unwrap() < 0.1, "{seen:?}");
}

#[test]
fn a_quiet_or_dense_song_counts_as_well() {
    // 20 dB down: the player's bands are decibels.
    let quiet: Tune = |t| kick(t).map(|v| (v - 0.28).max(0.0));
    assert!(strongest(quiet)[0] > 0.8);

    let dense: Tune = |t| {
        let mut bands = noise(t);
        put(&mut bands, KICK, 0.55 + 0.25 * hit(t, 2.0, 0.08));
        bands
    };
    assert!(strongest(dense)[0] > 0.8, "{:?}", strongest(dense));
}

/// How often `drop` was set off.
fn drops(tune: Tune, seconds: f32, fps: f32) -> Vec<f32> {
    let (mut at, mut before) = (Vec::new(), 0.0);
    play(
        &mut Ear::default(),
        tune,
        (0.0, seconds),
        fps,
        |time, sound| {
            if sound.drop > before + 0.5 {
                at.push(time);
            }
            before = sound.drop;
        },
    );
    at
}

#[test]
fn a_build_rises_and_drops_once() {
    let mut ear = Ear::default();
    play(&mut ear, rise, (0.0, BUILD_FROM), FPS, |_, _| {});
    assert!(ear.sound.build < 0.1, "groove: {}", ear.sound.build);

    let mut most = 0.0_f32;
    play(&mut ear, rise, (BUILD_FROM, DROP_AT), FPS, |_, sound| {
        most = most.max(sound.build);
    });
    assert!(most > 0.7, "build {most}");

    let at = drops(rise, 30.0, FPS);
    assert!(at.len() == 1 && (at[0] - DROP_AT).abs() < 0.1, "{at:?}");

    play(&mut ear, rise, (DROP_AT, DROP_AT + 2.0), FPS, |_, _| {});
    assert!(ear.sound.drop < 0.1 && ear.sound.build < 0.2);
}

#[test]
fn the_bass_after_silence_drops() {
    let tune: Tune = |t| {
        if (8.0..11.0).contains(&t) {
            [0.0; BANDS]
        } else {
            groove(t)
        }
    };
    let at = drops(tune, 16.0, FPS);
    assert!(at.len() == 1 && (at[0] - 11.0).abs() < 0.1, "{at:?}");
}

#[test]
fn an_even_beat_never_drops() {
    assert_eq!(drops(groove, 40.0, FPS), Vec::<f32>::new());
    assert_eq!(drops(kick, 40.0, FPS), Vec::<f32>::new());
}

#[test]
fn a_quiet_part_is_calm() {
    let mut ear = Ear::default();
    play(&mut ear, groove, (0.0, 12.0), FPS, |_, _| {});
    assert!(ear.sound.calm < 0.15, "{}", ear.sound.calm);

    // The pad alone, 20 dB down.
    let soft: Tune = |t| pad(t).map(|v| (v - 0.28).max(0.0));
    play(&mut ear, soft, (12.0, 18.0), FPS, |_, _| {});
    assert!(ear.sound.calm > 0.7, "{}", ear.sound.calm);
}

#[test]
fn the_colour_tells_bright_and_rough() {
    let colour = |tune: Tune| {
        let mut ear = Ear::default();
        play(&mut ear, tune, (0.0, 6.0), FPS, |_, _| {});
        (ear.sound.bright, ear.sound.rough)
    };
    let (low, high) = (colour(kick), colour(hat));
    assert!(low.0 < 0.25 && high.0 > 0.75, "{low:?} {high:?}");

    let (tone, hiss) = (colour(pad), colour(noise));
    assert!(tone.1 < 0.2 && hiss.1 > 0.8, "{tone:?} {hiss:?}");
}

#[test]
fn the_mood_glides_from_the_middle() {
    let mut ear = Ear::default();
    assert_eq!(ear.sound.mood, Mood::default());
    ear.set_mood(Mood {
        energy: 1.0,
        valence: 0.0,
        tempo: f32::NAN,
    });

    play(&mut ear, pad, (0.0, 0.5), FPS, |_, _| {});
    let soon = ear.sound.mood;
    assert!(soon.energy > 0.5 && soon.energy < 0.7, "{soon:?}");

    play(&mut ear, pad, (0.5, 20.0), FPS, |_, _| {});
    let late = ear.sound.mood;
    assert!(late.energy > 0.98 && late.valence < 0.02, "{late:?}");
    assert_eq!(late.tempo, 0.5);
}

/// Every new value of the ear, by name.
fn all(sound: &Sound) -> [(&'static str, f32); 11] {
    [
        ("low hit", sound.onset[0]),
        ("mid hit", sound.onset[1]),
        ("high hit", sound.onset[2]),
        ("calm", sound.calm),
        ("build", sound.build),
        ("drop", sound.drop),
        ("bright", sound.bright),
        ("rough", sound.rough),
        ("energy", sound.mood.energy),
        ("valence", sound.mood.valence),
        ("tempo", sound.mood.tempo),
    ]
}

#[test]
fn a_pause_lets_all_heard_sink() {
    let mut ear = Ear::default();
    play(&mut ear, rise, (0.0, 20.2), FPS, |_, _| {});
    for _ in 0..600 {
        ear.hear(&Heard::default(), 1.0 / FPS);
    }
    for (name, value) in &all(&ear.sound)[..8] {
        assert!(*value < 0.01, "{name} {value}");
    }

    // Going on is no drop.
    play(&mut ear, rise, (20.2, 22.0), FPS, |_, sound| {
        assert!(sound.drop < 0.01);
    });
}

#[test]
fn frame_rates_agree() {
    // The mean of every value in every two seconds.
    let means = |fps: f32| {
        let mut ear = Ear::default();
        let mut sums = [[0.0_f32; 11]; 15];
        play(&mut ear, rise, (0.0, 30.0), fps, |time, sound| {
            let slot = &mut sums[((time / 2.0) as usize).min(14)];
            for (sum, (_, value)) in slot.iter_mut().zip(all(sound)) {
                *sum += value / (2.0 * fps);
            }
        });
        sums
    };
    let usual = means(60.0);
    for fps in [30.0, 144.0] {
        let other = means(fps);
        for (slot, (a, b)) in usual.iter().zip(&other).enumerate() {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                let name = all(&Ear::default().sound)[i].0;
                assert!(
                    (a - b).abs() < 0.1,
                    "{name} at {fps} fps, slot {slot}: {a} {b}"
                );
            }
        }
    }
}

#[test]
fn the_same_input_gets_the_same_answer() {
    let run = || {
        let mut ear = Ear::default();
        play(&mut ear, rise, (0.0, 21.0), FPS, |_, _| {});
        all(&ear.sound)
    };
    assert_eq!(run(), run());
}

#[test]
fn broken_input_stays_in_range() {
    let odd = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -3.0,
        1e30,
        0.0,
        1.0,
    ];
    let mut ear = Ear::default();
    for i in 0..3000_usize {
        let value = |k: usize| odd[(i / 3 + k * 5) % odd.len()];
        let heard = Heard {
            level: value(0),
            low: value(1),
            mid: value(2),
            high: value(3),
            beats: (i as i32).wrapping_mul(1_000_003),
            bands: std::array::from_fn(value),
            running: i % 500 < 400,
        };
        let seconds = [1.0 / FPS, f32::NAN, f32::INFINITY, -1.0, 0.0, 1e9][i % 11 % 6];
        ear.hear(&heard, seconds);
        ear.set_mood(Mood {
            energy: value(0),
            valence: value(1),
            tempo: value(2),
        });

        let sound = &ear.sound;
        let old = [sound.level, sound.low, sound.mid, sound.high, sound.beat];
        let more = [sound.phase, sound.swell].into_iter().chain(sound.bands);
        for value in all(sound).map(|v| v.1).into_iter().chain(old).chain(more) {
            assert!((0.0..=1.0).contains(&value), "{value} at {i}");
        }
        assert!(sound.count.is_finite());
    }
}
