import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang

// Headtracking in the settings: on or off, what it does, the middle, and a look at whether
// it works. The camera is on for a test or for setting the middle only while this shows.
//
//   Headtracking
//   The music stays in the room … Its pictures are neither kept nor sent.
//   Keep the music in the room                                   [ on ]
//   ( the listener from above, while the camera is on: HeadView.qml )
//   The camera is on. Your head: 12° to the right.
//   [Test] [Set the middle] [Front is here] [Reset]
//   The camera stands 12° left of your middle.
ColumnLayout {
    id: section

    /** The KlangApp object. */
    property var app
    /** The setting `dsp.hearing` is "headphones". */
    property bool headphones: false
    /** The setting `head`: {follow, source, camera}. */
    property var asked: ({})
    /** The section is on the screen: a page left or a window closed is not. */
    property bool shown: true

    signal picked(string key, var value)

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var head: Tracking.of(status)
    // On speakers it is off; what was asked comes back with headphones.
    readonly property bool on: headphones && asked.follow === true
    readonly property var cameras: head.cameras || []
    readonly property bool films: Tracking.films(head)
    readonly property bool testing: head.test === true
    readonly property bool sounds: !!status.onAir || (!!status.song && !status.paused)
    /** A test or a middle was asked for here: ended when the section goes. */
    property bool wished: false
    readonly property bool watching: shown && films
    /** Degrees from and to which the head was seen since the camera came on, and last. */
    property real seenFrom: 0
    property real seenTo: 0
    property int last: 0

    function t(de, en) { return Lang.t(de, en) }

    function wish(what) {
        wished = what !== "done"
        app.headWish(what)
    }

    function leave() {
        if (wished && app) {
            wish("done")
        }
    }

    // On speakers no camera stays on for a test or a middle.
    onHeadphonesChanged: {
        if (!headphones) {
            leave()
        }
    }
    onShownChanged: {
        if (!shown) {
            leave()
        }
    }
    onWatchingChanged: {
        if (!app) {
            return
        }
        app.headWish(watching ? "watch" : "unwatch")
    }
    onFilmsChanged: {
        if (!films) {
            seenFrom = seenTo = last = 0
        }
    }
    onHeadChanged: {
        if (head.state === "seen") {
            last = head.yaw
            seenFrom = Math.min(seenFrom, head.yaw)
            seenTo = Math.max(seenTo, head.yaw)
        }
    }
    Component.onDestruction: {
        leave()
        if (watching && app) {
            app.headWish("unwatch")
        }
    }

    spacing: KanteStyle.unit(8)

    KanteSectionLabel {
        Layout.fillWidth: true
        Layout.topMargin: KanteStyle.unit(12)
        rule: true
        text: "Headtracking"
    }
    Words {
        objectName: "headAbout"
        text: section.t("Drehst du den Kopf, bleibt die Musik vorn im Raum stehen. Dafür schaut die Webcam zu, nur solange Musik läuft oder der Test offen ist. Ihre Bilder werden weder gespeichert noch gesendet.",
                        "Turn your head, and the music stays in front, in the room. The webcam watches for that, only while music plays or the test is open. Its pictures are neither kept nor sent.")
    }
    KanteSettingRow {
        id: follow
        objectName: "headRow"
        Layout.fillWidth: true
        title: section.t("Musik im Raum halten", "Keep the music in the room")
        hint: section.headphones ? "" : section.t("Geht nur mit „Hören über: Kopfhörer“.",
                                                  "Works only with \"Listen on: Headphones\".")
        Column {
            spacing: KanteStyle.unit(8)
            KanteSwitch {
                objectName: "headFollow"
                anchors.right: parent.right
                Accessible.name: follow.title
                enabled: section.headphones
                checked: section.on
                onToggled: section.picked("head.follow", checked)
            }
            KanteButton {
                objectName: "headPhones"
                anchors.right: parent.right
                visible: !section.headphones
                text: section.t("Auf Kopfhörer umstellen", "Switch to headphones")
                onClicked: section.picked("dsp.hearing", "headphones")
            }
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        // One camera leaves nothing to choose; a chosen one that is gone does.
        visible: section.cameras.length > 1 || (camera.chosen !== "" && section.cameras.indexOf(camera.chosen) < 0)
        title: section.t("Kamera", "Camera")
        KanteComboBox {
            id: camera
            objectName: "headCamera"
            enabled: section.headphones
            readonly property string chosen: section.asked.camera || ""
            Accessible.name: section.t("Kamera", "Camera")
            // One that is gone is named all the same.
            readonly property var names: chosen === "" || section.cameras.indexOf(chosen) >= 0 ? section.cameras
                : section.cameras.concat([chosen])
            model: [section.t("Erste Kamera", "First camera")].concat(names)
            currentIndex: chosen === "" ? 0 : names.indexOf(chosen) + 1
            onActivated: function (index) { section.picked("head.camera", index === 0 ? null : names[index - 1]) }
        }
    }
    HeadView {
        objectName: "headView"
        Layout.fillWidth: true
        visible: section.films
        // What the music gets, about thirty times a second.
        yaw: section.app && section.app.headYaw !== undefined ? section.app.headYaw : 0
        lost: section.head.state !== "seen"
        camera: section.head.middle || null
        seenFrom: section.seenFrom
        seenTo: section.seenTo
        words: state.text
    }
    Words {
        id: state
        objectName: "headState"
        visible: text !== ""
        text: {
            var said = section.on || section.films || section.testing || section.head.state === "failed"
                ? Tracking.said(section.head) : ""
            if (section.head.state === "lost" && section.last !== 0) {
                said += section.t(" Zuletzt: ", " Last: ") + Tracking.side(section.last) + "."
            }
            return said
        }
    }
    Words {
        objectName: "headHear"
        visible: section.testing && !(section.head.heard && section.sounds)
        text: section.t("Zum Hören muss Musik auf Kopfhörern laufen.", "To hear it, music has to play on headphones.")
    }
    Flow {
        Layout.fillWidth: true
        spacing: KanteStyle.unit(8)
        KanteButton {
            objectName: "headTest"
            enabled: section.headphones
            text: section.testing ? section.t("Fertig", "Done") : section.t("Testen", "Test")
            onClicked: section.wish(section.testing ? "done" : "test")
        }
        KanteButton {
            objectName: "headCalibrate"
            enabled: section.headphones && !Tracking.calibrating(section.head)
            text: section.t("Mitte einstellen", "Set the middle")
            onClicked: section.wish("calibrate")
        }
        KanteButton {
            objectName: "headCentre"
            visible: !section.headphones || section.films
            enabled: section.headphones && !Tracking.calibrating(section.head)
            text: section.t("Vorn ist hier", "Front is here")
            onClicked: section.app.headWish("front")
        }
        KanteButton {
            objectName: "headReset"
            enabled: section.headphones
            visible: !!section.head.middle
            text: section.t("Zurücksetzen", "Reset")
            Accessible.name: section.t("Mitte zurücksetzen", "Reset the middle")
            onClicked: section.app.headWish("reset")
        }
    }
    Words {
        objectName: "headCalibration"
        /** What was last said to a screen reader. */
        property string announced: ""
        property bool going: false
        visible: text !== ""
        text: Tracking.calibration(section.head)
        // The focus stays on the button: a screen reader is told how it goes.
        onTextChanged: {
            announced = Tracking.spoken(section.head, going)
            going = Tracking.calibrating(section.head)
            if (announced !== "" && Accessible.announce) {
                Accessible.announce(announced)
            }
        }
    }
    Words {
        objectName: "headPlace"
        Layout.bottomMargin: KanteStyle.unit(8)
        text: Tracking.place(section.head)
    }

    component Words: QQC2.Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
    }
}
