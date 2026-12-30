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
    // SideWheel takes the wheel; this one keeps the mouse from dragging.
    Wheel {
        target: kept
        keys: false
    }

    SideWheel {
        view: kept
    }

    Row {
        id: row
        spacing: KanteStyle.unit(8)
        // Room for the focus ring.
        padding: KanteStyle.unit(4)

        Repeater {
            model: kept.filters
            delegate: KanteChip {
                required property var modelData
                objectName: "kept:" + modelData.name
                text: KanteStyle.platformText(modelData.name)
                checkable: true
                choice: true
                checked: Filter.isSet(modelData, kept.picks, kept.order)
                removable: true
                onClicked: kept.picked(modelData)
                onRemoveRequested: kept.removed(modelData.name)
                // Space presses the chip, not the player's pause.
                Keys.onShortcutOverride: function (event) { event.accepted = event.key === Qt.Key_Space }
            }
        }
    }
}
