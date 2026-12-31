import QtQuick
import QtQuick.Controls as QQC2
import Kante

// A slider on a page that scrolls. The wheel is the page's: a slider turned in passing would
// change a setting. Plasma's style takes it in the slider's background, whatever
// `wheelEnabled` says.
QQC2.Slider {
    id: slider
    /** The page's `Wheel`. */
    property Wheel pager

    wheelEnabled: false
    KanteSliderSkin { control: slider }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.NoButton
        onWheel: function (wheel) { slider.pager.turn(wheel) }
    }
}
