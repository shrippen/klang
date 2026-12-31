import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "volume.js" as Volume

// The volume in the player's card and in a mode's bar: [mute][slider]. The wheel steps it as the keys do.
Item {
    id: row

    /** The KlangApp object. */
    property var app

    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    readonly property real volume: Volume.of(settings)
    readonly property string percent: Math.round(volume * 100) + " %"
    /** The list it stands in, if any: while that scrolls the wheel is the list's. */
    property Flickable within: null
    /** That list's `Wheel`, to scroll it as it does itself; without one it is moved by hand. */
    property var pager: null
    /** Of the button and the slider: Qt.TabFocus where a click must not take the keys. */
    property int partsFocus: Qt.StrongFocus
    readonly property bool held: slider.pressed
    signal muteUsed()

    implicitWidth: parts.implicitWidth
    implicitHeight: parts.implicitHeight

    function write(value) {
        app.setSetting("output.volume", JSON.stringify(value))
    }

    function mute() { write(volume > 0 ? 0 : Volume.back(settings)) }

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
            focusPolicy: row.partsFocus
            onClicked: {
                row.mute()
                row.muteUsed()
            }
        }
        QQC2.Slider {
            id: slider
            objectName: "volume"
            focusPolicy: row.partsFocus
            Layout.fillWidth: true
            from: 0
            to: 1
            // A drag does not end this binding; an assignment from JS would.
            value: row.volume
            // For the arrow keys on the focused slider.
            stepSize: Volume.STEP
            Accessible.name: Lang.t("Lautstärke ", "Volume ") + row.percent
            QQC2.ToolTip.visible: hovered || pressed
            QQC2.ToolTip.text: KanteStyle.tipText(row.percent)
            onMoved: row.write(value)
            KanteSliderSkin { control: slider }
        }
    }

    // Above the parts: Plasma's slider takes the wheel by itself.
    NotchWheel {
        anchors.fill: parent
        within: row.within
        pager: row.pager
        onNotched: function (notches) { row.write(Volume.stepped(row.volume, notches * Volume.STEP)) }
    }
}
