import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// A star on a station: filled once it is kept.
KanteToolButton {
    id: button

    property bool kept: false

    objectName: "keep"
    display: QQC2.AbstractButton.IconOnly
    icon.name: kept ? "starred-symbolic" : "non-starred-symbolic"
    text: kept ? Lang.t("Nicht mehr merken", "Stop keeping") : Lang.t("Sender merken", "Keep the station")
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered
    // Space held down clicks over and over otherwise.
    Keys.onPressed: function (event) { event.accepted = event.isAutoRepeat }
    Keys.onReleased: function (event) { event.accepted = event.isAutoRepeat }
}
