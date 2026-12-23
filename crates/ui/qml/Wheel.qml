import QtQuick
import org.kde.kirigami as Kirigami
import Kante

// Scrolls a view as KDE's programs do, instead of Qt Quick's own flicking: the system's lines
// per notch, eased and interruptible, a touchpad 1:1, no dragging with the mouse (touch still
// does), no overshoot; focus moved by key stays in sight. One per view:
//
//   Wheel { target: list }
Kirigami.WheelHandler {
    id: wheel

    /** Page Up/Down, Home, End and arrows scroll; off where the view has keys of its own. */
    property bool keys: true
    /** The view follows the keyboard's focus; off where it has its own way. */
    property bool follows: true
    property KanteFocusFollow focusFollow: KanteFocusFollow {
        flickable: wheel.target as Flickable
        enabled: wheel.follows
    }

    filterMouseEvents: true
    keyNavigationEnabled: keys
    onTargetChanged: {
        if (target) {
            (target as Flickable).boundsBehavior = Flickable.StopAtBounds
        }
    }

    // A list guesses its length until its last rows are made: scrolled to the guessed end it
    // would stand past the real one.
    property Timer settled: Timer {
        interval: 100
        onTriggered: wheel.keepInside()
    }
    property Connections length: Connections {
        target: wheel.target
        function onContentHeightChanged() { wheel.settled.restart() }
        function onContentYChanged() { wheel.settled.restart() }
    }
    function keepInside() {
        var view = target as Flickable
        if (view && !view.moving && view.atYEnd) {
            view.returnToBounds()
        }
    }

    // A wheel turned on something above the view that would keep it, as a slider does.
    function turn(event) {
        var pixels = event.pixelDelta.y || event.angleDelta.y / 120 * verticalStepSize
        if (pixels > 0) {
            scrollUp(pixels)
        } else if (pixels < 0) {
            scrollDown(-pixels)
        }
    }
}
