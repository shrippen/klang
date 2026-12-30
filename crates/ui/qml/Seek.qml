import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "time.js" as Time

// The place in the song: a slider with the time gone and the length under it.
ColumnLayout {
    id: seek

    /** The KlangApp object. */
    property var app
    /** Where the song is and how long it is, in seconds. */
    property real position: 0
    property real length: 0
    /** The song plays: a place can be gone to. */
    property bool playable: false
    /** An internet radio: no place to go to, only the time heard. */
    property bool live: false
    /** The wheel over the slider, for a page that scrolls. */
    signal wheeled(var wheel)

    // How far an arrow key goes in the song.
    readonly property real keySeconds: 5

    spacing: 0

    Item {
        Layout.fillWidth: true
        implicitHeight: slider.implicitHeight

        QQC2.Slider {
            id: slider
            objectName: "seek"
            anchors.fill: parent
            from: 0
            to: Math.max(1, seek.length)
            enabled: seek.playable && !seek.live
            // A knob would look as if it could be moved.
            opacity: seek.live ? 0 : 1
            Accessible.name: seek.live ? "Live" : Lang.t("Stelle im Song", "Place in the song")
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
                value: seek.live ? 0 : seek.position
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
        Rectangle {
            objectName: "liveLine"
            visible: seek.live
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
            text: Time.clock(slider.pressed ? slider.value : seek.position)
            font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
            color: KanteStyle.mutedTextColor
        }
        Item { Layout.fillWidth: true }
        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "length"
            text: seek.live ? "Live" : Time.clock(seek.length)
            font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
            color: KanteStyle.mutedTextColor
        }
    }
}
