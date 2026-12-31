//! The ride in a real window, its pictures counted: nobody sees it, or nothing moves, and no
//! picture is drawn. Vulkan's validation layer watches. Needs an X server, Vulkan and that
//! layer, so it runs only when asked for:
//!
//!   KLANG_RHI=vulkan tools/headless.sh cargo test -p klang-ui -- --ignored unseen

// the measuring test and the pages say what they saw
#![allow(clippy::print_stdout)]

use std::process::Command;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

use crate::stage;

#[path = "milk_test.rs"]
mod milk;

const NAME: &str = "stage_test::a_ride_unseen_or_at_rest_draws_nothing";
/// Set for the process that shows the window.
const WATCHED: &str = "KLANG_STAGE_WATCHED";
/// The loader's word that the layer is in.
const LAYER_IN: &str = "Insert instance layer \"VK_LAYER_KHRONOS_validation\"";
/// The one rule whose messages may pass, in the forms of `KNOWN`. naga (wgpu's shader
/// translator) gives every struct and array type a memory layout, which spirv-val rejects on
/// a variable of the shader's own. Harmless, and not ours to mend (gfx-rs/wgpu#7696).
const RULE: &str = "VUID-StandaloneSpirv-None-10684";
/// Both parts of a form: where the layout comes from, and the variable that has it.
const KNOWN: [[&str; 2]; 3] = [
    [
        "the Function storage class has an explicit layout from the Offset decoration",
        "OpVariable %_ptr_Function__struct_",
    ],
    [
        "the Function storage class has an explicit layout from the ArrayStride decoration",
        "OpVariable %_ptr_Function__arr_",
    ],
    [
        "the Private storage class has an explicit layout from the ArrayStride decoration",
        "OpVariable %_ptr_Private__arr_",
    ],
];

/// The layer's messages in `log` that nothing excuses. Qt starts each with `vkDebug:`.
fn unknown(log: &str) -> Vec<&str> {
    let mut parts = log.split("vkDebug:");
    let before = parts.next().filter(|text| text.contains("VUID-"));
    let form = |message: &str| {
        KNOWN
            .iter()
            .any(|parts| parts.iter().all(|part| message.contains(part)))
    };
    // Another rule in the same piece: a message that started without `vkDebug:`.
    let ruled = |message: &str| message.matches("VUID-").count() == message.matches(RULE).count();
    let known = |message: &&str| message.contains(RULE) && ruled(message) && form(message);
    before
        .into_iter()
        .chain(parts.filter(|message| !known(message)))
        .collect()
}

/// One step after the other: do something, let it settle, then see whether the count moves.
/// Exits with 0, with 9 if the window stood still while the ride was made, or 10 plus the number of the first step that did otherwise.
const PAGE: &str = r#"import QtQuick
import QtQuick.Window
import org.shrippen.klang.stage
Window {
    id: win
    visible: true; width: 320; height: 240

    Item {
        id: page
        anchors.fill: parent
        // Leaving the mode destroys the item, opening it makes a new one.
        Loader {
            id: holder
            active: false
            anchors.fill: parent
            sourceComponent: TrainRide {
                stops: '[{"key":1,"id":"a","title":"One"},{"key":2,"id":"b","title":"Two"}]'
                line: '{"current":1,"left":100}'
                running: true
                onReadyChanged: if (ready) {
                    win.stood = Math.max(win.stood, Date.now() - win.answered)
                    console.warn("ride: the window stood still for " + win.stood + " ms")
                    if (win.stood > win.most) {
                        Qt.exit(9)
                    }
                    if (win.at === 0) {
                        clock.start()
                    }
                    console.warn("ride: ready after " + (Date.now() - win.asked) + " ms")
                }
            }
        }
    }
    readonly property var ride: holder.item
    property real asked: Date.now()
    // The mode opens in a window that is up already.
    Timer {
        interval: 1000; running: true
        onTriggered: {
            win.asked = win.answered = Date.now()
            holder.active = true
        }
    }
    // The window answers while the engine is made: the longest it did not, in ms.
    property real answered: Date.now()
    property real stood: 0
    Timer {
        interval: 5; repeat: true; running: win.ride !== null && !win.ride.ready
        onTriggered: {
            var now = Date.now()
            win.stood = Math.max(win.stood, now - win.answered)
            win.answered = now
        }
    }
    // As in the app, what is told changes all the while the music plays.
    Timer {
        interval: 33; repeat: true; running: win.ride !== null && win.ride.running
        onTriggered: ride.level = ride.level > 0.5 ? 0.2 : 0.8
    }

    readonly property var steps: [
        { name: "playing", run: function () {}, moves: true, settle: 3000 },
        // 1.5 s at the rate asked for, on a screen that would take any number.
        { name: "thirty a second", run: function () { ride.rate = 30 }, moves: true, least: 30, most: 50 },
        { name: "as the screen", run: function () { ride.rate = 0 }, moves: true, least: 60 },
        { name: "paused", run: function () { ride.running = false }, moves: false, settle: 8000 },
        { name: "resumed", run: function () { ride.running = true }, moves: true },
        { name: "resized", run: function () { win.width = 480; win.height = 300 }, moves: true },
        { name: "minimized", run: function () { win.showMinimized() }, moves: false },
        { name: "restored", run: function () { win.showNormal() }, moves: true },
        { name: "window hidden", run: function () { win.visible = false }, moves: false },
        { name: "window shown", run: function () { win.visible = true }, moves: true },
        { name: "item invisible", run: function () { ride.visible = false }, moves: false },
        { name: "item visible", run: function () { ride.visible = true }, moves: true },
        { name: "another page", run: function () { page.visible = false }, moves: false },
        { name: "page back", run: function () { page.visible = true }, moves: true },
        { name: "left", run: function () { holder.active = false }, moves: false },
        { name: "reopened", run: function () {
            win.asked = win.answered = Date.now(); holder.active = true
            // What the timer does not tell: kept by the journey between two pictures.
            ride.low = 0.5; ride.mid = 0.75; ride.high = 1; ride.spectrum = "[0.5]"
        }, moves: true }
    ]
    property int at: 0
    readonly property int most: 300
    property int mark: -1
    Timer {
        id: clock
        interval: 100
        onTriggered: {
            var step = win.steps[win.at]
            if (step === undefined) {
                Qt.exit(0)
                return
            }
            if (win.mark === -1) {
                step.run()
                win.mark = -2
                clock.interval = step.settle || 2000
            } else if (win.mark === -2) {
                win.mark = win.ride ? win.ride.frames : 0
                clock.interval = 1500
            } else {
                var drawn = win.ride ? win.ride.frames - win.mark : 0
                console.warn("ride: " + step.name + ": " + drawn + " pictures in 1.5 s")
                if ((drawn > 0) !== step.moves || drawn < (step.least || 0) || drawn > (step.most || drawn)) {
                    Qt.exit(10 + win.at)
                    return
                }
                win.at++
                win.mark = -1
                clock.interval = 1
            }
            clock.restart()
        }
    }
}"#;

#[test]
#[ignore = "needs an X server and Vulkan"]
fn a_ride_unseen_or_at_rest_draws_nothing() {
    if std::env::var_os(WATCHED).is_some() {
        show();
        return;
    }

    watch(NAME, &[]);
}

/// Runs the test `name` again in a process of its own with the validation layer on, which
/// must be asked for before Qt starts and speaks to stderr. Fails as that one does, or
/// where the layer says something.
fn watch(name: &str, envs: &[(&str, &str)]) {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--ignored", "--nocapture"])
        .env(WATCHED, "1")
        .env("QSG_RHI_DEBUG_LAYER", "1")
        // As the first time ever: the driver translates every shader.
        .env("__GL_SHADER_DISK_CACHE", "0")
        .env("MESA_SHADER_CACHE_DISABLE", "true")
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .env("VK_LOADER_DEBUG", "layer")
        .envs(envs.iter().copied())
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    // The loader's own lines would bury the rest.
    let said: Vec<&str> = log
        .lines()
        .filter(|line| !line.contains("[Vulkan Loader]"))
        .collect();
    let said = said.join("\n");

    assert!(out.status.success(), "{said}");
    assert!(log.contains(LAYER_IN), "no validation layer: {said}");
    let unknown = unknown(&said);
    assert!(unknown.is_empty(), "the validation layer: {unknown:#?}");
    for line in said.lines().filter(|l| l.starts_with("qml: ")) {
        println!("{line}");
    }
}

/// Loads `page` into Qt and returns what it exits with.
fn open(page: &str) -> i32 {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("page.qml");
    std::fs::write(&file, page).unwrap();

    stage::environment();
    stage::register();
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    let url = QUrl::from_local_file(&QString::from(file.to_str().unwrap()));
    engine.as_mut().unwrap().load(&url);
    app.as_mut().unwrap().exec()
}

/// Shows the page and takes its steps; then what the item passed on of the sound.
fn show() {
    let code = open(PAGE);

    assert_ne!(code, 9, "the window stood still");
    assert_eq!(code, 0, "step {} did otherwise", code - 10);
    let (levels, spectrum) = stage::SOUNDED
        .lock()
        .unwrap()
        .clone()
        .expect("the sound never reached the journey");
    assert_eq!(
        (&levels[1..], spectrum.as_str()),
        (&[0.5, 0.75, 1.0][..], "[0.5]")
    );
}

#[test]
fn only_known_messages_of_the_layer_pass() {
    let says = |[layout, variable]: [&str; 2]| {
        format!("vkDebug: {RULE}\n{layout}\n  %5 = {variable}28 %7\n")
    };
    let known: String = KNOWN.map(says).concat();
    assert!(unknown(&format!("ride: ready\n{known}{known}")).is_empty());

    // The parts of two forms make none, nor does a form under another rule.
    let mixed = says([KNOWN[0][0], KNOWN[1][1]]);
    let ruled = says(KNOWN[1]).replace(RULE, "VUID-StandaloneSpirv-None-04633");
    let other = "vkDebug: VUID-VkSamplerCreateInfo-anisotropyEnable-01070\n";
    assert_eq!(unknown(&format!("{mixed}{known}{ruled}{other}")).len(), 3);
    let bare = "Validation Error: [ VUID-x ]";
    assert_eq!(unknown(bare).len(), 1);
    assert_eq!(unknown(&format!("{known}{bare}")).len(), 1);
}
