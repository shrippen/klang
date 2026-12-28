//! Milkdrop in real windows, its pictures counted, Vulkan's validation layer watching. As
//! `stage_test.rs`:
//!
//!   KLANG_RHI=vulkan tools/headless.sh cargo test -p klang-ui -- --ignored unseen

use std::fs;

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::{WATCHED, open, watch};
use crate::stage::measure::{MODE, Mode, SAMPLES, Sample};

const NAME: &str = "stage_test::milk::milkdrop_unseen_or_at_rest_draws_nothing";
const BASIC: &str = "stage_test::milk::milkdrop_unseen_in_two_windows_of_one_thread";

/// Says where the page saves what it saw.
const SHOTS: &str = "KLANG_MILK_SHOTS";

/// Exits with 0, or with 10 plus the number of the first step that did otherwise.
const PAGE: &str = r#"import QtQuick
import QtQuick.Window
import org.shrippen.klang.stage
Window {
    id: win
    visible: true; width: 320; height: 240

    property bool live: false
    property real position: 100
    property var sound: []
    property string heard: ""
    Component.onCompleted: {
        for (var i = 0; i < 2048; ++i) {
            var v = Math.round(12000 * Math.sin(i / 7) + 6000 * Math.sin(i / 61))
            sound.push(v, -v)
        }
        clock.start()
    }
    // As in the app: the samples come all the while the music plays.
    Timer {
        interval: 33; repeat: true; running: win.live
        onTriggered: {
            win.position += 0.033
            win.sound.push(win.sound.shift(), win.sound.shift())
            win.heard = JSON.stringify({ rate: 44100, samples: win.sound })
        }
    }
    component Milk: MilkdropItem {
        folder: "@FOLDER@"
        song: "a"
        grid: '{"id":"a","bars":[0,2,4]}'
        position: win.position
        samples: win.heard
        live: win.live
    }

    Item {
        id: page
        anchors.fill: parent
        Loader {
            id: cover
            active: true
            anchors.fill: parent
            sourceComponent: Milk {}
        }
        Loader {
            id: preview
            active: false
            width: 96; height: 96
            sourceComponent: Milk {}
        }
    }
    Window {
        id: mini
        visible: false; width: 200; height: 200
        Loader {
            id: small
            active: mini.visible
            anchors.fill: parent
            sourceComponent: Milk {}
        }
    }

    function items() { return [cover.item, preview.item, small.item].filter(Boolean) }
    function frames() { return items().map(function (i) { return i.frames }) }
    property string kept: ""
    function shot(name) {
        if ("@SHOTS@" !== "") {
            page.grabToImage(function (r) { r.saveToFile("@SHOTS@/" + name + ".png") })
        }
    }

    // Making the engine takes the driver's time, most on a busy machine.
    function shown(loader) {
        return function () { return loader.item !== null && loader.item.status === MilkdropItem.Shown }
    }
    property int waited: 0

    readonly property var steps: [
        { name: "paused from the start", run: function () {}, moves: false,
          until: function () { return shown(cover)() && !cover.item.drawing },
          check: function () { win.shot("opened-paused"); return cover.item.status === MilkdropItem.Shown && cover.item.ready && !cover.item.drawing } },
        { name: "playing", run: function () { win.live = true }, moves: true, until: shown(cover),
          check: function () { win.shot("playing"); return cover.item.status === MilkdropItem.Shown && cover.item.presets === 2 && cover.item.drawing } },
        { name: "paused", run: function () { win.live = false }, moves: false,
          check: function () { win.shot("paused"); return !cover.item.drawing } },
        { name: "next while paused", run: function () { win.kept = cover.item.preset; cover.item.next() }, moves: false,
          check: function () { return cover.item.preset !== win.kept && cover.item.presetName !== "" } },
        { name: "resized while paused", run: function () { win.width = 400; win.height = 280 }, moves: false,
          check: function () { win.shot("paused-resized"); return cover.item.ready } },
        { name: "resumed", run: function () { win.live = true }, moves: true },
        { name: "resized", run: function () { win.width = 480; win.height = 300 }, moves: true },
        { name: "minimized", run: function () { win.showMinimized() }, moves: false,
          check: function () { return !cover.item.drawing } },
        { name: "restored", run: function () { win.showNormal() }, moves: true },
        { name: "window hidden", run: function () { win.visible = false }, moves: false },
        { name: "window shown", run: function () { win.visible = true }, moves: true },
        { name: "item invisible", run: function () { cover.item.visible = false }, moves: false },
        { name: "item visible", run: function () { cover.item.visible = true }, moves: true },
        { name: "left", run: function () { cover.active = false }, moves: false },
        { name: "reopened", run: function () { cover.active = true }, moves: true, until: shown(cover) },
        { name: "with a preview", run: function () { preview.active = true }, moves: true,
          check: function () { win.shot("preview"); return preview.item.ready } },
        { name: "paused with a preview", run: function () { win.live = false }, moves: false },
        { name: "next beside a preview, paused", run: function () { win.kept = cover.item.preset; cover.item.next() }, moves: false,
          check: function () { return cover.item.preset !== win.kept && preview.item.preset === cover.item.preset } },
        { name: "both left", run: function () { cover.active = false; preview.active = false }, moves: false },
        { name: "both opened while paused", run: function () { cover.active = true; preview.active = true }, moves: false,
          until: function () { return shown(cover)() && !cover.item.drawing },
          check: function () { return preview.item.ready && preview.item.status === MilkdropItem.Shown && preview.item.preset === cover.item.preset } },
        { name: "preview left", run: function () { win.live = true; preview.active = false }, moves: true },
        { name: "miniplayer beside", run: function () { mini.visible = true }, moves: true, until: shown(small),
          check: function () { return small.item.status === MilkdropItem.Shown } },
        { name: "miniplayer alone", run: function () { win.visible = false }, moves: true, visibleOnly: 1 },
        { name: "miniplayer changes", run: function () { win.kept = small.item.preset; small.item.next() }, moves: true, visibleOnly: 1,
          check: function () { return small.item.preset !== win.kept } },
        { name: "miniplayer follows", run: function () { small.item.follow = win.kept }, moves: true, visibleOnly: 1,
          check: function () { return small.item.preset === win.kept } },
        { name: "back to the window", run: function () { win.visible = true; mini.visible = false }, moves: true }
    ]
    property int at: 0
    property var mark: null
    property bool ran: false
    Timer {
        id: clock
        interval: 1000
        onTriggered: {
            var step = win.steps[win.at]
            if (step === undefined) {
                Qt.exit(0)
                return
            }
            if (!win.ran) {
                step.run()
                win.ran = true
                clock.interval = step.settle || 2500
            } else if (win.mark === null && step.until && !step.until() && win.waited < 90) {
                win.waited++
                clock.interval = 1000
            } else if (win.mark === null) {
                win.waited = 0
                win.mark = win.frames()
                clock.interval = 1500
            } else {
                var now = win.frames()
                var drawn = now.map(function (n, i) { return n - (win.mark[i] || 0) })
                console.warn("milk: " + step.name + ": " + drawn.join(" ") + " pictures in 1.5 s")
                // every item drew, or none
                var from = step.visibleOnly || 0
                var moved = drawn.slice(from)
                var fine = step.moves ? moved.length > 0 && moved.every(function (n) { return n > 0 })
                                      : drawn.every(function (n) { return n === 0 })
                if (!fine || (step.check && !step.check())) {
                    var c = cover.item || {}
                    console.warn("milk: status " + c.status + " presets " + c.presets + " drawing " + c.drawing + " ready " + c.ready + " preset " + c.presetName)
                    Qt.exit(10 + win.at)
                    return
                }
                win.at++
                win.mark = null
                win.ran = false
                clock.interval = 1
            }
            clock.restart()
        }
    }
}"#;

/// Two presets of our own: a wave that leaves trails.
const PRESET: &str = "fDecay=0.96
fWaveAlpha=1.0
fWaveScale=1.5
zoom=1.03
rot=0.05
per_frame_1=wave_r=0.5+0.5*sin(time);
per_frame_2=wave_g=0.5+0.5*sin(time*1.3);
per_frame_3=wave_b=1;
";

#[test]
#[ignore = "needs an X server and Vulkan"]
fn milkdrop_unseen_or_at_rest_draws_nothing() {
    if std::env::var_os(WATCHED).is_some() {
        show();
        return;
    }
    watch(NAME, &[]);
}

/// Qt's "basic" render loop: both windows draw on one thread, each on a device of its own.
#[test]
#[ignore = "needs an X server and Vulkan"]
fn milkdrop_unseen_in_two_windows_of_one_thread() {
    if std::env::var_os(WATCHED).is_some() {
        show();
        return;
    }
    // that thread is the test's here, and lactea needs more than its 2 MiB
    let stack = klang_milkdrop::STACK.to_string();
    watch(
        BASIC,
        &[("QSG_RENDER_LOOP", "basic"), ("RUST_MIN_STACK", &stack)],
    );
}

fn show() {
    let folder = tempfile::tempdir().unwrap();
    // unlike ones: the shelf shows a preset kept twice once
    for (name, wave) in [("one", 0), ("two", 6)] {
        let preset = folder.path().join(format!("{name}.milk"));
        fs::write(preset, format!("{PRESET}nWaveMode={wave}\n")).unwrap();
    }
    let shots = std::env::var(SHOTS).unwrap_or_default();
    let page = PAGE
        .replace("@FOLDER@", folder.path().to_str().unwrap())
        .replace("@SHOTS@", &shots);

    let code = open(&page);

    assert_eq!(code, 0, "step {} did otherwise", code - 10);
}

const FOLDER: &str = "KLANG_MILK_FOLDER";

/// Changes from preset to preset in an item of 3840 x 2160 and notes how long the opening
/// held the window up. The window stays small: an invisible X server takes a third of a
/// second to show a 4K one, and the card would idle meanwhile.
const LARGE: &str = r#"import QtQuick
import QtQuick.Window
import org.shrippen.klang.stage
Window {
    id: win
    visible: true; width: 640; height: 360

    property var sound: []
    property string heard: ""
    Component.onCompleted: {
        for (var i = 0; i < 2048; ++i) {
            var v = Math.round(12000 * Math.sin(i / 7) + 6000 * Math.sin(i / 61))
            sound.push(v, -v)
        }
    }
    Timer {
        interval: 33; repeat: true; running: true
        onTriggered: {
            win.sound.push(win.sound.shift(), win.sound.shift())
            win.heard = JSON.stringify({ rate: 44100, samples: win.sound })
        }
    }
    // The window answers: the longest it did not, in ms.
    property real answered: Date.now()
    property real stood: 0
    Timer {
        interval: 5; repeat: true; running: true
        onTriggered: {
            var now = Date.now()
            if (cover.active) {
                win.stood = Math.max(win.stood, now - win.answered)
            }
            win.answered = now
        }
    }
    Loader {
        id: cover
        active: false
        width: 3840; height: 2160
        sourceComponent: MilkdropItem {
            folder: "@FOLDER@"
            song: "a"
            samples: win.heard
            live: true
        }
    }
    property real asked: 0
    Timer {
        interval: 1000; running: true
        onTriggered: {
            win.asked = win.answered = Date.now()
            cover.active = true
            opening.start()
        }
    }
    Timer {
        id: opening
        interval: 5; repeat: true
        onTriggered: {
            if (cover.item.status === MilkdropItem.Shown) {
                console.warn("milk: first picture after " + (Date.now() - win.asked) + " ms, the window stood still for " + win.stood + " ms")
                stop()
                each.start()
            }
        }
    }
    property int at: 0
    Timer {
        id: each
        interval: 8000; repeat: true
        onTriggered: {
            win.at++
            if (win.at === @PRESETS@) {
                Qt.exit(0)
                return
            }
            cover.item.next()
        }
    }
}"#;

/// Presets measured.
const MEASURED: usize = 12;

/// Set for the run that only notes when the draws came.
const UNTIMED: &str = "KLANG_MILK_PACE";
/// After a change both presets are drawn.
const BLEND: Duration = Duration::from_millis(2500);
/// The budget set for the train ride, and a frame at 60 Hz, in ms.
const RIDE_MS: f32 = 5.0;
const FRAME_MS: f32 = 1000.0 / 60.0;
/// The frames the show judges before it draws smaller, and the median it does so above.
const JUDGED: usize = 60;
const SHRINKS_MS: f32 = 10.0;

fn at(sorted: &[f32], share: f32) -> f32 {
    sorted[((sorted.len() - 1) as f32 * share).round() as usize]
}

fn times(what: &str, all: &[f32]) {
    let mut sorted = all.to_vec();
    sorted.sort_by(f32::total_cmp);
    let over = |ms: f32| sorted.iter().filter(|&&t| t > ms).count();
    println!(
        "4K gpu | {what} | n {} | median {:.2} | p99 {:.2} | max {:.2} | >5 ms {} | >16.7 ms {}",
        sorted.len(),
        at(&sorted, 0.5),
        at(&sorted, 0.99),
        at(&sorted, 1.0),
        over(RIDE_MS),
        over(FRAME_MS),
    );
}

fn gaps(what: &str, all: &[f32]) {
    let mut sorted = all.to_vec();
    sorted.sort_by(f32::total_cmp);
    let over = |ms: f32| sorted.iter().filter(|&&t| t > ms).count();
    println!(
        "4K pace | {what} | n {} | median {:.2} | p99 {:.2} | max {:.2} | >25 ms {} | >33.4 ms {}",
        sorted.len(),
        at(&sorted, 0.5),
        at(&sorted, 0.99),
        at(&sorted, 1.0),
        over(1.5 * FRAME_MS),
        over(2.0 * FRAME_MS + 0.1),
    );
}

/// The samples of one preset after the other.
fn by_preset(samples: &[Sample]) -> Vec<&[Sample]> {
    samples.chunk_by(|a, b| a.preset == b.preset).collect()
}

fn report(samples: &[Sample], mode: Mode) {
    let presets = by_preset(samples);
    let (mut blends, mut settled) = (Vec::new(), Vec::new());
    for own in &presets {
        let began = own[0].at;
        let (mut blend, mut rest) = (Vec::new(), Vec::new());
        for (i, sample) in own.iter().enumerate() {
            let value = match mode {
                Mode::Times => sample.gpu_ms,
                _ if i == 0 => continue,
                _ => (sample.at - own[i - 1].at).as_secs_f32() * 1000.0,
            };
            let side = if sample.at - began < BLEND {
                &mut blend
            } else {
                &mut rest
            };
            side.push(value);
        }
        let what = &own[0].preset;
        if !rest.is_empty() {
            match mode {
                Mode::Times => {
                    times(what, &rest);
                    let shrunk = rest.as_chunks::<JUDGED>().0.iter().any(|c| {
                        let mut c = c.to_vec();
                        c.sort_by(f32::total_cmp);
                        c[JUDGED / 2] > SHRINKS_MS
                    });
                    if shrunk {
                        println!("4K gpu | {what} | was slow enough to be drawn smaller");
                    }
                }
                _ => gaps(what, &rest),
            }
        }
        blends.extend(blend);
        settled.extend(rest);
    }
    let all: Vec<f32> = blends.iter().chain(&settled).copied().collect();
    let line = match mode {
        Mode::Times => times,
        _ => gaps,
    };
    line("all, after the blends", &settled);
    line("all, blending", &blends);
    line("all", &all);
    println!("4K | {} presets seen", presets.len());
}

/// Not a test of behaviour: prints what a draw costs on this card. `KLANG_MILK_FOLDER` names
/// the presets.
#[test]
#[ignore = "measures, on a free card"]
fn times_at_4k() {
    let folder = std::env::var(FOLDER).expect("a folder of presets");
    let mode = match std::env::var_os(UNTIMED) {
        Some(_) => Mode::Pace,
        None => Mode::Times,
    };
    MODE.store(mode as u8, Ordering::Relaxed);
    let page = LARGE
        .replace("@FOLDER@", &folder)
        .replace("@PRESETS@", &MEASURED.to_string());

    assert_eq!(open(&page), 0);

    let samples = SAMPLES.lock().unwrap();
    assert!(!samples.is_empty(), "nothing drawn");
    report(&samples, mode);
}
