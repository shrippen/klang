import QtQuick
import Kante
import "scroll.js" as Scroll

// The wheel over a row that scrolls sideways: a mouse wheel turns one way only, so both ways go
// along the row, to its ends and no further. Focus moved by key stays in sight, as `Wheel` does
// it up and down. One per row, beside its `Wheel`, whose handling this comes before:
//
//   SideWheel { view: list }
WheelHandler {
    id: side

    required property Flickable view
    /** The row follows the keyboard's focus; off where it has its own way. */
    property bool follows: true

    /** The person turns the wheel; the row moves after this. */
    signal turned()

    // On the row itself: a list's content item has no height to be hit.
    parent: view
    target: null
    onWheel: function (event) {
        side.turned()
        side.moveTo(view.contentX - side.pixels(event.pixelDelta.x, event.angleDelta.x) - side.pixels(event.pixelDelta.y, event.angleDelta.y))
    }

    // The way in px as `Wheel` counts it: a touchpad's own, else the system's lines per notch.
    function pixels(pixel, angle) {
        return pixel || angle / 120 * Scroll.LINE * Qt.styleHints.wheelScrollLines
    }

    function moveTo(x) {
        var end = view.originX + Math.max(0, view.contentWidth - view.width)
        view.contentX = Math.max(view.originX, Math.min(end, x))
    }

    // The same item again, as after another window had the focus, leaves the row where it is.
    readonly property Item focusItem: view && view.Window.window ? view.Window.activeFocusItem : null
    property Item lastFocus: null
    onFocusItemChanged: {
        if (!focusItem || focusItem === lastFocus) {
            return
        }
        lastFocus = focusItem
        if (follows && focusItem.focusReason !== Qt.MouseFocusReason) {
            reveal(focusItem)
        }
    }

    // The least move that shows `item` of this row, with room for its focus ring.
    function reveal(item) {
        var inside = item.parent
        while (inside && inside !== view.contentItem) {
            inside = inside.parent
        }
        if (!inside) {
            return
        }

        var room = KanteStyle.unit(4)
        var x = item.mapToItem(view.contentItem, 0, 0).x
        moveTo(Math.max(x + item.width + room - view.width, Math.min(view.contentX, x - room)))
    }
}
