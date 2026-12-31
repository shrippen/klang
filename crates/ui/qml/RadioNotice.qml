import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "radio.js" as Radio

// Under a mode while an internet radio plays: what the mode would show of a song is missing,
// and why. A footer, so it covers nothing; once per station, counted when closed or
// after it stood a while.
Kirigami.InlineMessage {
    id: notice

    /** `status.onAir`, or null. */
    property var air: null

    readonly property string station: air ? air.id : ""

    objectName: "radioNotice"
    type: Kirigami.MessageType.Information
    // Kirigami guesses the format.
    text: KanteStyle.tipText(air ? Lang.t("Internetradio: %1. Einen Song aus deiner Bibliothek gibt es gerade nicht.",
                                          "Internet radio: %1. There is no song of your library right now.").arg(air.name) : "")
    showCloseButton: true

    // How long it stands until it counts as read.
    property int standMs: 6000

    // Set, not bound: the close button sets `visible` too (as in `TroubleMessage`).
    visible: false
    function come() {
        visible = station !== "" && !Radio.isNoticed(station)
        stood.stop()
        if (visible) {
            stood.start()
        }
    }
    onStationChanged: come()
    Component.onCompleted: come()
    // Closed by the person, while the page still shows.
    onVisibleChanged: {
        if (!visible && station !== "" && parent && parent.visible) {
            Radio.setNoticed(station)
        }
    }

    Timer {
        id: stood
        interval: notice.standMs
        onTriggered: {
            if (notice.visible) {
                Radio.setNoticed(notice.station)
            }
        }
    }
}
