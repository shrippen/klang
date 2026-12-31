import QtQuick
import Kante

// The wheel over a control that it steps: a notch at a time, and not while the list the control
// stands in rolls it under the pointer. Sideways rolling steps nothing. Lies over the control;
// buttons pass through.
//
//   touchpad  15 15 15 15 15 15 15 15  ─▶  one notch
MouseArea {
    id: area

    /** The list the control stands in, if any: while that scrolls the wheel is the list's. */
    property Flickable within: null
    /** That list's `Wheel`, to scroll it as it does itself; without one it is moved by hand. */
    property var pager: null
    signal notched(int notches)

    // Eighths of a degree in one notch of a wheel; touchpads send less at a time.
    readonly property int notch: 120
    property int turned: 0

    // By hand: refused, the wheel would go to what lies below, not to the list.
    function scroll(notches) {
        var top = within.originY - within.topMargin
        var end = Math.max(top, within.originY + within.contentHeight - within.height)
        within.contentY = Math.max(top, Math.min(end, within.contentY - notches * KanteStyle.unit(60)))
    }

    acceptedButtons: Qt.NoButton
    onWheel: function (wheel) {
        // The list brought the control under the pointer; at its end it may stand still.
        if (scrolling.running) {
            scrolling.restart()
            if (pager) {
                pager.turn(wheel)
            } else {
                scroll(wheel.angleDelta.y / notch)
            }
            return
        }
        if (Math.abs(wheel.angleDelta.x) > Math.abs(wheel.angleDelta.y)) {
            return
        }
        turned += wheel.angleDelta.y
        var notches = Math.trunc(turned / notch)
        if (notches === 0) {
            return
        }
        turned -= notches * notch
        area.notched(notches)
    }

    Timer { id: scrolling; interval: 400 }
    Connections {
        target: area.within
        function onContentYChanged() { scrolling.restart() }
    }
}
