import QtQuick
import org.kde.kirigami as Kirigami
import "lang.js" as Lang

// Over a mode while an internet radio plays: what the mode would show of a song is missing,
// and why. Closed by the person, it comes again with the next station.
Kirigami.InlineMessage {
    id: notice

    /** `status.onAir`, or null. */
    property var air: null

    readonly property string station: air ? air.id : ""

    objectName: "radioNotice"
    z: 10
    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Kirigami.Units.largeSpacing }
    type: Kirigami.MessageType.Information
    text: air ? Lang.t("Internetradio: %1. Einen Song aus deiner Bibliothek gibt es gerade nicht.",
                       "Internet radio: %1. There is no song of your library right now.").arg(air.name) : ""
    showCloseButton: true

    // Set, not bound: the close button sets `visible` too (as in `TroubleMessage`).
    visible: false
    onStationChanged: visible = station !== ""
    Component.onCompleted: visible = station !== ""
}
