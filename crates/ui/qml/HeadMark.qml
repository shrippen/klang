import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang

// Says that the camera is on, where no "Front is here" button does: a sign with a tool tip
// and words for a screen reader, no button.
Item {
    id: mark

    /** The player's parsed status. */
    property var status: ({})
    readonly property var head: Tracking.of(status)

    visible: Tracking.films(head)
    implicitWidth: KanteStyle.unit(20)
    implicitHeight: implicitWidth
    Accessible.role: Accessible.StaticText
    Accessible.name: Lang.t("Kamera an", "Camera on")
    Accessible.description: Tracking.said(head)

    Kirigami.Icon {
        anchors.fill: parent
        source: "camera-web"
        Accessible.ignored: true
    }
    HoverHandler { id: pointed }
    QQC2.ToolTip.text: KanteStyle.tipText(Tracking.said(head))
    QQC2.ToolTip.visible: pointed.hovered
}
