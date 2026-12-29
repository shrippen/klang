import QtQuick
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang

// Whether the music stays in the room while the head turns, by the webcam. Under "Listen on";
// only headphones can do it.
//
//   Keep the music in the room                         [ on ]
//   Turn your head, and the music stays …     [Front is here]   (while the camera is on)
//   The camera is on. Your head: 12° to the right.  [camera ▾]   (with more than one)
KanteSettingRow {
    id: row

    /** The KlangApp object. */
    property var app
    /** The setting `dsp.hearing` is "headphones". */
    property bool headphones: false
    /** The setting `head`: {follow, source, camera}. */
    property var asked: ({})

    signal picked(string key, var value)

    readonly property var head: Tracking.of(app ? JSON.parse(app.status) : null)
    readonly property bool on: asked.follow === true
    readonly property var cameras: head.cameras || []

    title: Lang.t("Musik im Raum halten", "Keep the music in the room")
    hint: {
        var lines = [Lang.t("Drehst du den Kopf, bleibt die Musik vorn stehen. Dafür schaut die Webcam zu, solange Musik läuft. Ihre Bilder werden weder gespeichert noch gesendet.",
                            "Turn your head, and the music stays in front. The webcam watches for that while music plays. Its pictures are neither kept nor sent.")]
        if (!headphones) {
            lines.push(Lang.t("Nur mit „Hören über: Kopfhörer“.", "Only with \"Listen on: Headphones\"."))
        } else if (on) {
            lines.push(Tracking.said(head))
        }
        return lines.join("\n").trim()
    }

    Column {
        spacing: KanteStyle.unit(8)
        KanteSwitch {
            objectName: "headFollow"
            anchors.right: parent.right
            Accessible.name: row.title
            enabled: row.headphones || row.on
            checked: row.on
            onToggled: row.picked("head.follow", checked)
        }
        KanteButton {
            objectName: "headCentre"
            anchors.right: parent.right
            visible: row.on && Tracking.films(row.head)
            text: Lang.t("Vorn ist hier", "Front is here")
            onClicked: row.app.centreHead()
        }
        KanteComboBox {
            id: camera
            objectName: "headCamera"
            anchors.right: parent.right
            // One camera leaves nothing to choose; a chosen one that is gone does.
            visible: row.on && (row.cameras.length > 1 || (chosen !== "" && row.cameras.indexOf(chosen) < 0))
            readonly property string chosen: row.asked.camera || ""
            Accessible.name: Lang.t("Kamera", "Camera")
            // One that is gone is named all the same.
            readonly property var names: chosen === "" || row.cameras.indexOf(chosen) >= 0 ? row.cameras
                                                                                           : row.cameras.concat([chosen])
            model: [Lang.t("Erste Kamera", "First camera")].concat(names)
            currentIndex: chosen === "" ? 0 : names.indexOf(chosen) + 1
            onActivated: function (index) { row.picked("head.camera", index === 0 ? null : names[index - 1]) }
        }
    }
}
