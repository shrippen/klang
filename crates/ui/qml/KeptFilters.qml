import QtQuick
import Kante
import "albumfilter.js" as Filter

// The filters kept, a chip each in one line that scrolls sideways.
Flickable {
    id: kept

    /** As `Filter.parse` gives them. */
    property var filters: []
    /** What is set now: its chip is filled. */
    property var picks: []
    property var order: []

    signal picked(var entry)
    signal removed(string name)

    implicitHeight: row.height
    contentWidth: row.width
    contentHeight: row.height
    flickableDirection: Flickable.HorizontalFlick
    clip: true
    // Its own WheelHandler below comes first; this one keeps the mouse from dragging.
    Wheel {
        target: kept
        keys: false
    }

    // A mouse wheel turns one way only: here it goes sideways.
    WheelHandler {
        onWheel: function (event) {
            var end = Math.max(0, kept.contentWidth - kept.width)
            kept.contentX = Math.max(0, Math.min(end, kept.contentX - event.angleDelta.x - event.angleDelta.y))
        }
    }

    // Where the keys go is in sight.
    function show(chip) {
        contentX = Math.max(chip.x + chip.width - width, Math.min(contentX, chip.x))
    }

    Row {
        id: row
        spacing: KanteStyle.unit(8)
        // Room for the focus ring.
        padding: KanteStyle.unit(4)

        Repeater {
            model: kept.filters
            delegate: KanteChip {
                id: chip
                required property var modelData
                objectName: "kept:" + modelData.name
                text: modelData.name
                checkable: true
                choice: true
                checked: Filter.isSet(modelData, kept.picks, kept.order)
                removable: true
                onClicked: kept.picked(modelData)
                onRemoveRequested: kept.removed(modelData.name)
                onActiveFocusChanged: if (activeFocus) { kept.show(chip) }
                // Space presses the chip, not the player's pause.
                Keys.onShortcutOverride: function (event) { event.accepted = event.key === Qt.Key_Space }
            }
        }
    }
}
