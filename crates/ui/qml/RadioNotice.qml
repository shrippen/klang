import QtQuick
import org.kde.kirigami as Kirigami
import "lang.js" as Lang
import "radio.js" as Radio

// Under a mode while an internet radio plays: what the mode would show of a song is missing,
// and why. A footer, so it covers nothing; once per station.
Kirigami.InlineMessage {
    id: notice

    /** `status.onAir`, or null. */
    property var air: null

    readonly property string station: air ? air.id : ""

    objectName: "radioNotice"
    type: Kirigami.MessageType.Information
    text: air ? Lang.t("Internetradio: %1. Einen Song aus deiner Bibliothek gibt es gerade nicht.",
                       "Internet radio: %1. There is no song of your library right now.").arg(air.name) : ""
    showCloseButton: true

    // Set, not bound: the close button sets `visible` too (as in `TroubleMessage`).
    visible: false
    // The station it last looked at: asked twice while the page is made.
    property string seen: ""
    function come() {
        if (station === seen) {
            return
        }
        seen = station
        visible = station !== "" && Radio.firstNotice(station)
    }
    onStationChanged: come()
    Component.onCompleted: come()
}
