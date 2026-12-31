import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang

// "Front is here", in "Jetzt" as long as the camera is on, so one always knows. It stands
// between the name and `HeadKeys`: coming and going it takes width from the name only, and
// nothing on the page moves up or down.
KanteToolButton {
    id: key

    /** The KlangApp object. */
    property var app
    /** The player's parsed status. */
    property var status: ({})
    readonly property var head: Tracking.of(status)

    visible: Tracking.films(head)
    display: QQC2.AbstractButton.IconOnly
    icon.name: "camera-web"
    text: Lang.t("Vorn ist hier", "Front is here")
    // Its name says what it does; this, that the camera is on.
    Accessible.description: Tracking.said(head)
    // The camera's trouble is the system's own words: never read as markup.
    QQC2.ToolTip.text: KanteStyle.tipText(Tracking.said(head) + "\n" + Lang.t(
        "Klick: Vorn ist, wohin du gerade schaust.", "Click: the front is where you look now."))
    QQC2.ToolTip.visible: hovered
    onClicked: app.centreHead()
}
