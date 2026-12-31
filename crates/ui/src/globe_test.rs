//! The globe mode in a real window, on the real globe item and the stand-in app
//! (`qml/tests/FakeApp.qml`) with invented places: it comes up, a rest plays the place under
//! the crosshair, and pictures of it are written where `KLANG_SHOTS` names a folder. Needs an
//! X server and Vulkan, so it runs only when asked for:
//!
//!   KLANG_RHI=vulkan tools/headless.sh cargo test -p klang-ui -- --ignored globe

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

use crate::stage;

/// Exit codes of the page: the step that did not happen.
const PAGE: &str = r#"import QtQuick
import QtQuick.Window
import Kante

Window {
    id: win
    visible: true; width: WIDTH; height: HEIGHT
    color: "black"

    function arg(name, fallback) { return fallback }

    // Invented places around real spots: the first the busiest.
    readonly property var spots: [
        ["Nordhafen", 53.6, 10.0, 240], ["Auenfurt", 52.5, 13.4, 180], ["Weidenbrück", 50.9, 6.9, 90],
        ["Falkenried", 48.1, 11.6, 130], ["Steinau", 50.1, 8.7, 60], ["Lindgau", 51.3, 12.4, 45],
        ["Hallerdorf", 49.4, 11.1, 30], ["Birkholm", 55.7, 12.6, 110], ["Vessant", 48.9, 2.3, 200],
        ["Brackwell", 51.5, -0.1, 220], ["Zaandorp", 52.4, 4.9, 80], ["Morvaux", 45.8, 4.8, 55],
        ["Orsolo", 45.5, 9.2, 95], ["Castelmare", 41.9, 12.5, 100], ["Wrzosow", 52.2, 21.0, 70],
        ["Praslin", 50.1, 14.4, 65], ["Donauried", 48.2, 16.4, 75], ["Sólvík", 59.3, 18.1, 85],
        ["Puerto Alva", 40.4, -3.7, 160], ["Faro Alto", 38.7, -9.1, 50], ["Kestrin", 47.5, 19.0, 40],
        ["Vardesh", 44.8, 20.5, 35], ["Elvegård", 59.9, 10.7, 45], ["Tallow", 53.3, -6.3, 40]
    ]
    readonly property var places: spots.map(function (s, i) {
        return { id: "p" + i, name: s[0], country: "DE", kind: "town", lat: s[1], lon: s[2], stations: s[3] }
    }).concat([
        { id: "a0", name: "Deutschland", country: "DE", kind: "area", lat: 51.1, lon: 10.4, stations: 900 },
        { id: "a1", name: "Frankreich", country: "FR", kind: "area", lat: 46.6, lon: 2.4, stations: 400 }
    ])
    readonly property var berlin: ({ id: "p1", stations: [
        { id: "s1", name: "Auenfunk 88.4", tags: [], codec: "MP3", bitrate: 128, secure: true },
        { id: "s2", name: "Spreewelle", tags: [], codec: "AAC", bitrate: 96, secure: false }
    ] })

    property var app
    property var page
    property int at: 0
    property int mark: 0

    Component.onCompleted: {
        KanteStyle.kind = KanteStyle.Kind.Kante
        KanteStyle.preferLight = LIGHT
        KanteStyle.preferDark = !LIGHT
        app = Qt.createComponent("file://QML/tests/FakeApp.qml").createObject(win, { places: JSON.stringify(places) })
        var maker = Qt.createComponent("file://QML/modes/Globus.qml")
        // As `pageStack.push` does: made without a window, then put into one.
        page = maker.createObject(null, { app: app, window: win,
            width: Qt.binding(function () { return win.width }), height: Qt.binding(function () { return win.height }) })
        if (page) {
            page.parent = contentItem
        } else {
            console.warn("globe: " + maker.errorString())
            Qt.exit(1)
        }
    }

    function stageItem() {
        var item = null
        function find(o) {
            if (o.objectName === "stage") { item = o.item }
            for (var i = 0; !item && i < o.children.length; i++) { find(o.children[i]) }
        }
        find(page)
        return item
    }

    function next(ok) {
        if (ok) {
            at++
            mark = 0
        } else if (++mark > 200) {
            Qt.exit(10 + at)
        }
    }

    function shoot(name) {
        if ("SHOTS" === "") {
            at++
            return
        }
        at++
        contentItem.grabToImage(function (result) {
            result.saveToFile("SHOTS/" + name + ".png")
            win.shots++
        })
    }
    property int shots: 0

    Timer {
        interval: 100; running: true; repeat: true
        onTriggered: {
            var stage = win.stageItem()
            if (win.at === 0) {
                win.app.end("places", "ok")
                win.next(true)
            } else if (win.at === 1) {
                // With Vulkan the search opens only when asked for.
                win.next(stage !== null && stage.ready && win.page.panel === "")
            } else if (win.at === 2) {
                // A click's way: fly to Auenfurt and rest there.
                stage.look(48, 8, 0.6)
                win.page.aimed = "p1"
                stage.fly("p1")
                win.page.steer()
                win.next(true)
            } else if (win.at === 3) {
                win.next(win.app.count("place") > 0)
            } else if (win.at === 4) {
                win.app.place = JSON.stringify(win.berlin)
                win.app.end("place", "ok")
                win.next(win.app.count("tuneStation") === 1)
            } else if (win.at === 5) {
                win.app.status = JSON.stringify({ onAir: { id: "live", name: "Auenfunk 88.4", state: "playing",
                    why: "", title: "", station: "s1", placeId: "p1" } })
                win.app.level = 0.6
                win.next(stage.underCross(24) === "p1")
            } else if (win.at === 6 && ++win.mark > 25) {
                win.shoot("NAME_ort")
            } else if (win.at === 7 && (win.shots === 1 || "SHOTS" === "")) {
                stage.look(46, 8, 2.6)
                win.mark = 0
                win.at++
            } else if (win.at === 8 && ++win.mark > 20) {
                win.shoot("NAME_kugel")
            } else if (win.at === 9 && (win.shots === 2 || "SHOTS" === "")) {
                stage.look(50, 10, 0.6)
                win.page.find()
                win.mark = 0
                win.at++
            } else if (win.at === 10 && ++win.mark > 20) {
                win.shoot("NAME_liste")
            } else if (win.at === 11 && (win.shots === 3 || "SHOTS" === "")) {
                Qt.exit(0)
            }
        }
    }
}"#;

/// The window's size and look, as the pictures are named.
const LOOKS: [(&str, u32, u32, bool); 4] = [
    ("breit_dunkel", 1280, 720, false),
    ("breit_hell", 1280, 720, true),
    ("schmal_dunkel", 460, 860, false),
    ("schmal_hell", 460, 860, true),
];

#[test]
#[ignore = "needs an X server and Vulkan"]
fn the_globe_comes_up_and_a_rest_plays() {
    let look = std::env::var("KLANG_GLOBE_LOOK").unwrap_or_else(|_| LOOKS[0].0.into());
    let (name, width, height, light) = LOOKS.into_iter().find(|l| l.0 == look).unwrap();
    let qml = format!("{}/qml", env!("CARGO_MANIFEST_DIR"));
    let page = PAGE
        .replace("WIDTH", &width.to_string())
        .replace("HEIGHT", &height.to_string())
        .replace("LIGHT", &light.to_string())
        .replace("NAME", name)
        .replace("QML", &qml)
        .replace("SHOTS", &std::env::var("KLANG_SHOTS").unwrap_or_default());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("page.qml");
    std::fs::write(&file, page).unwrap();

    stage::environment();
    stage::register();
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    engine
        .as_mut()
        .unwrap()
        .add_import_path(&QString::from(&qml));
    let url = QUrl::from_local_file(&QString::from(file.to_str().unwrap()));
    engine.as_mut().unwrap().load(&url);
    let code = app.as_mut().unwrap().exec();
    assert_eq!(code, 0, "step {} did not happen", code - 10);
}
