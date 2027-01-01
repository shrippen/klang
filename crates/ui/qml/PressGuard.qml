import QtQuick

// A press held while its row is reused is not a tap on the song that row shows then: the
// wheel turned under it. Qt keeps the press of a Kante row across the reuse.
//
//   PressGuard { id: press; target: row }     row.onClicked: if (!press.stale) ...
QtObject {
    id: guard

    /** The KanteListRow. */
    property Item target
    /** The press that is held began on another song. */
    property bool stale: false

    function pooled() {
        stale = target.pressed
    }

    property Connections release: Connections {
        target: guard.target
        function onPressedChanged() {
            // Later: the tap is told as the press ends.
            if (!guard.target.pressed) {
                Qt.callLater(function () { guard.stale = false })
            }
        }
    }
}
