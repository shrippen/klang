import QtQuick

// What one takes hold of on the line: a press let go where it began is a tap, else a drag
// whose way is told in `space`'s coordinates (they stay while the gripped item moves).
MouseArea {
    id: grip

    required property Item space
    property bool draggable: true
    property point offset: Qt.point(0, 0)
    property bool dragging: false
    property point from

    signal tapped()
    signal dropped(point way)

    preventStealing: draggable
    hoverEnabled: true
    cursorShape: dragging ? Qt.ClosedHandCursor : draggable ? Qt.OpenHandCursor : Qt.PointingHandCursor

    function reset() {
        dragging = false
        offset = Qt.point(0, 0)
    }

    onPressed: function (mouse) { from = mapToItem(space, mouse.x, mouse.y) }
    onPositionChanged: function (mouse) {
        if (!pressed || !draggable) {
            return
        }
        var at = mapToItem(space, mouse.x, mouse.y)
        var way = Qt.point(at.x - from.x, at.y - from.y)
        if (!dragging && Math.hypot(way.x, way.y) < Qt.styleHints.startDragDistance) {
            return
        }
        dragging = true
        offset = way
    }
    onReleased: {
        // A copy: `offset` itself would read what `reset` leaves.
        var way = Qt.point(offset.x, offset.y)
        var dragged = dragging
        reset()
        dragged ? dropped(way) : tapped()
    }
    onCanceled: reset()
}
