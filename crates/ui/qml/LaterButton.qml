import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Puts an album aside to hear later, or takes it off the list again.
KanteToolButton {
    id: button

    /** The KlangApp object. */
    property var app
    /** The album's id. */
    property string albumId

    readonly property bool noted: app && albumId ? JSON.parse(app.laterIds).indexOf(albumId) >= 0 : false

    objectName: "later"
    display: QQC2.AbstractButton.IconOnly
    icon.name: noted ? "bookmark-remove" : "bookmark-new"
    checkable: true
    checked: noted
    text: Lang.t("Später hören", "Listen later")
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered
    onClicked: {
        if (noted) {
            app.unnoteLater(albumId)
            return
        }
        app.noteLater(albumId)
    }
}
