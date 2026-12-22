import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "volume.js" as Volume

// The volume in the player's card: [mute][slider]. The wheel steps it as the keys do.
Item {
    id: row

    /** The KlangApp object. */
    property var app

    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    readonly property real volume: Volume.of(settings)
    readonly property string percent: Math.round(volume * 100) + " %"
    /** What mute silenced; 0 while there is none. */
    property real before: 0

    implicitWidth: parts.implicitWidth
    implicitHeight: parts.implicitHeight

    function write(value) {
        app.setSetting("output.volume", JSON.stringify(value))
    }

    function mute() {
        if (volume > 0) {
            before = volume
            write(0)
            return
        }
        write(before || Volume.DEFAULT)
    }

    function icon() {
        if (volume <= 0) {
            return "audio-volume-muted"
        }
        if (volume < 1 / 3) {
            return "audio-volume-low"
        }
        return volume < 2 / 3 ? "audio-volume-medium" : "audio-volume-high"
    }

    RowLayout {
        id: parts
        anchors.fill: parent
        spacing: KanteStyle.unit(8)

        KanteToolButton {
            objectName: "mute"
            display: QQC2.AbstractButton.IconOnly
            icon.name: row.icon()
            text: (row.volume > 0 ? Lang.t("Stumm schalten", "Mute") : Lang.t("Ton an", "Unmute"))
                + Lang.t(", Lautstärke ", ", volume ") + row.percent
            QQC2.ToolTip.text: text
            QQC2.ToolTip.visible: hovered
            onClicked: row.mute()
        }
        QQC2.Slider {
            id: slider
            objectName: "volume"
            Layout.fillWidth: true
            from: 0
            to: 1
            // A drag does not end this binding; an assignment from JS would.
            value: row.volume
            // For the arrow keys on the focused slider.
            stepSize: Volume.STEP
            Accessible.name: Lang.t("Lautstärke ", "Volume ") + row.percent
            QQC2.ToolTip.visible: hovered || pressed
            QQC2.ToolTip.text: row.percent
            onMoved: row.write(value)
            KanteSliderSkin { control: slider }
        }
    }

    // Above the parts: Plasma's slider takes the wheel by itself.
    MouseArea {
        // Eighths of a degree in one notch of a wheel; touchpads send less at a time.
        readonly property int notch: 120
        property int turned: 0

        anchors.fill: parent
        acceptedButtons: Qt.NoButton
        onWheel: function (wheel) {
            turned += wheel.angleDelta.y
            var notches = Math.trunc(turned / notch)
            if (notches === 0) {
                return
            }
            turned -= notches * notch
            row.write(Volume.stepped(row.volume, notches * Volume.STEP))
        }
    }
}
