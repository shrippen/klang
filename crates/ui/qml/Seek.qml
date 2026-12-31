import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "time.js" as Time
import "tempo.js" as Tempo

// The place in the song: a slider with the time gone and the length under it. A click on the
// length shows the time left instead, and back (the setting `time-left`).
//
// An internet radio held on tape is sought from the oldest held to live, with a mark where a
// title began; under it the time behind live, and "Live" goes there:
//
//   ●──|─────────|────◉───────
//   −12:30                 Live
ColumnLayout {
    id: seek

    /** The KlangApp object. */
    property var app
    /** Where the song is and how long it is, in seconds. */
    property real position: 0
    property real length: 0
    /** The song plays: a place can be gone to. */
    property bool playable: false
    /** An internet radio: without a tape no place to go to, only the time heard. */
    property bool live: false
    /** `status.onAir` of an internet radio, or null. */
    property var air: null
    /** The wheel over the slider, for a page that scrolls. */
    signal wheeled(var wheel)

    // How far an arrow key goes in the song.
    readonly property real keySeconds: 5

    // A station held on tape, so many seconds of it.
    readonly property real held: live && air ? air.held || 0 : 0
    readonly property bool rewinds: held > 0

    // What the person sees as gone: under their hand, else the song's.
    readonly property real gone: slider.pressed ? slider.value : position
    // Behind the live sound, likewise; under a second it is live.
    readonly property real behind: !rewinds ? 0 : slider.pressed ? held - slider.value : air.behind || 0
    readonly property bool late: behind >= 1
    // A length not known yet has no rest.
    readonly property bool known: !live && length > 0
    readonly property bool showsLeft: known && !!app && JSON.parse(app.settings)["time-left"] === true

    spacing: 0

    // The end of the tape; asked for by name, so it sounds, also out of a pause.
    function goLive() {
        app.seek(held)
        if (air.state === "paused") {
            app.resume()
        }
    }

    Item {
        Layout.fillWidth: true
        implicitHeight: slider.implicitHeight

        QQC2.Slider {
            id: slider
            objectName: "seek"
            anchors.fill: parent
            from: 0
            to: Math.max(1, seek.rewinds ? seek.held : seek.length)
            enabled: seek.rewinds || (seek.playable && !seek.live)
            // A knob would look as if it could be moved.
            opacity: seek.live && !seek.rewinds ? 0 : 1
            Accessible.name: seek.rewinds
                ? (seek.late ? Lang.t("Stelle im Sender, %1 hinter live", "Place in the station, %1 behind live")
                                   .arg(Time.clock(seek.behind))
                             : Lang.t("Stelle im Sender, live", "Place in the station, live"))
                : seek.live ? "Live" : Lang.t("Stelle im Song", "Place in the song")
            KanteSliderSkin { control: slider }

            function go(seconds) {
                value = Math.max(from, Math.min(to, seconds))
                settle.restart()
                seek.app.seek(value)
            }

            // Follows the song, except while a hand is on it; the song follows on release. The app
            // tells the status only ten times a second: what the hand has just done stays until
            // its answer must be in.
            Timer { id: settle; interval: 300 }
            Binding on value {
                when: !slider.pressed && !settle.running
                value: seek.rewinds ? seek.held - (seek.air.behind || 0) : seek.live ? 0 : seek.position
                restoreMode: Binding.RestoreNone
            }
            onPressedChanged: {
                if (!pressed) {
                    go(value)
                }
            }
            Keys.onLeftPressed: go(value - seek.keySeconds)
            Keys.onRightPressed: go(value + seek.keySeconds)

            // The wheel is the page's, over the slider too. Plasma's style takes it in the
            // slider's background, whatever `wheelEnabled` says: it is caught above that.
            wheelEnabled: false
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.NoButton
                onWheel: function (wheel) { seek.wheeled(wheel) }
            }
        }
        // Where a title began, on the knob's way.
        Repeater {
            // Their number: the marks wander with every status once the tape is full, and are
            // not to be made anew for it.
            model: seek.rewinds ? (seek.air.marks || []).length : 0
            Rectangle {
                required property int index
                readonly property var mark: (seek.air && seek.air.marks || [])[index] || ({ at: 0, title: "" })
                readonly property string title: mark.title
                readonly property real knob: slider.handle ? slider.handle.width : 0

                objectName: "mark" + index
                x: slider.leftPadding + knob / 2 + (slider.availableWidth - knob) * mark.at / slider.to - width / 2
                anchors.verticalCenter: parent.verticalCenter
                width: KanteStyle.unit(2)
                height: KanteStyle.unit(12)
                color: KanteStyle.mutedTextColor

                // Wider than the mark, so a pointer finds it.
                Item {
                    anchors.centerIn: parent
                    width: KanteStyle.unit(8)
                    height: parent.height
                    HoverHandler { id: over }
                }
                QQC2.ToolTip.text: KanteStyle.tipText(title)
                QQC2.ToolTip.visible: over.hovered
            }
        }
        Rectangle {
            objectName: "liveLine"
            visible: seek.live && !seek.rewinds
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
            height: KanteStyle.unit(4)
            color: KanteStyle.sunkenColor
        }
    }
    RowLayout {
        Layout.fillWidth: true
        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "position"
            text: !seek.rewinds ? Time.clock(seek.gone) : seek.late ? "−" + Time.clock(seek.behind) : ""
            font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
            color: KanteStyle.mutedTextColor
        }
        Item { Layout.fillWidth: true }
        QQC2.AbstractButton {
            id: end
            objectName: "length"
            enabled: seek.known || (seek.rewinds && seek.late)
            // A click leaves the keys where they are.
            focusPolicy: Qt.TabFocus
            text: seek.live ? "Live"
                : seek.showsLeft ? Time.left(seek.length, seek.gone, Tempo.ratio(JSON.parse(seek.app.status)))
                : Time.clock(seek.length)
            Accessible.name: seek.rewinds && seek.late ? Lang.t("Zurück zu live", "Back to live")
                : !seek.known ? text
                : seek.showsLeft ? Lang.t("Restzeit %1, Länge zeigen", "%1 left, show the length").arg(text)
                : Lang.t("Länge %1, Restzeit zeigen", "Length %1, show the time left").arg(text)
            onClicked: seek.rewinds ? seek.goLive()
                : seek.app.setSetting("time-left", JSON.stringify(!seek.showsLeft))
            Keys.onReturnPressed: clicked()
            Keys.onEnterPressed: clicked()
            contentItem: QQC2.Label {
                textFormat: Text.PlainText
                text: end.text
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
                color: seek.rewinds && seek.late ? KanteStyle.textColor : KanteStyle.mutedTextColor
            }
            background: Rectangle {
                color: "transparent"
                border.width: end.visualFocus ? KanteStyle.borderWidth : 0
                border.color: KanteStyle.focusColor
            }
        }
    }
}
