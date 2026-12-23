import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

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
    /** The wheel over the slider, for a page that scrolls. */
    signal wheeled(var wheel)

    // How far an arrow key goes in the song.
    readonly property real keySeconds: 5

    spacing: 0

    QQC2.Slider {
        id: slider
        objectName: "seek"
        Layout.fillWidth: true
        from: 0
        to: Math.max(1, seek.length)
        enabled: seek.playable
        Accessible.name: Lang.t("Stelle im Song", "Place in the song")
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
            value: seek.position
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
    RowLayout {
        Layout.fillWidth: true
        QQC2.Label {
            objectName: "position"
            text: Coming.clock(slider.pressed ? slider.value : seek.position)
            font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
            color: KanteStyle.mutedTextColor
        }
        Item { Layout.fillWidth: true }
        QQC2.Label {
            text: Coming.clock(seek.length)
            font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
            color: KanteStyle.mutedTextColor
        }
    }
}
