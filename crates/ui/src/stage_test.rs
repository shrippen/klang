//! The ride in a real window, its pictures counted: nobody sees it, or nothing moves, and no
//! picture is drawn. Needs an X server and Vulkan, so it runs only when asked for:
//!
//!   KLANG_RHI=vulkan tools/headless.sh cargo test -p klang-ui -- --ignored unseen

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

use crate::stage;

/// One step after the other: do something, let it settle, then see whether the count moves.
/// Exits with 0, or 10 plus the number of the first step that did otherwise.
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
            anchors.fill: parent
            sourceComponent: TrainRide {
                stops: '[{"key":1,"id":"a","title":"One"},{"key":2,"id":"b","title":"Two"}]'
                line: '{"current":1,"left":100}'
                running: true
                onReadyChanged: if (ready) {
                    console.warn("ride: ready after " + (Date.now() - win.asked) + " ms")
                }
            }
        }
    }
    readonly property var ride: holder.item
    property real asked: Date.now()
    // As in the app, what is told changes all the while the music plays.
    Timer {
        interval: 33; repeat: true; running: win.ride !== null && win.ride.running
        onTriggered: ride.level = ride.level > 0.5 ? 0.2 : 0.8
    }

    readonly property var steps: [
        { name: "playing", run: function () {}, moves: true, settle: 3000 },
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
        { name: "reopened", run: function () { win.asked = Date.now(); holder.active = true }, moves: true }
    ]
    property int at: 0
    property int mark: -1
    Timer {
        id: clock
        interval: 100; running: true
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
                if ((drawn > 0) !== step.moves) {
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
    let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, Into::into);
    let page = base.join(format!("klang-ride-{}.qml", std::process::id()));
    std::fs::write(&page, PAGE).unwrap();

    stage::environment();
    stage::register();
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    let file = QUrl::from_local_file(&QString::from(page.to_str().unwrap()));
    engine.as_mut().unwrap().load(&file);
    let code = app.as_mut().unwrap().exec();
    let _ = std::fs::remove_file(&page);

    assert_eq!(code, 0, "step {} did otherwise", code - 10);
}
