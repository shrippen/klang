import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming
import "begun.js" as Begun

// "Weiterhören": albums and radios put on and left before their end. A tap plays one on from
// its place. Empty, it is not there.
ColumnLayout {
    id: list

    /** The KlangApp object. */
    property var app
    readonly property var begun: app ? JSON.parse(app.begun) : []
    signal played()

    visible: begun.length > 0
    spacing: 0

    readonly property real thumb: KanteStyle.unit(36)

    KanteSectionLabel {
        Layout.fillWidth: true
        Layout.bottomMargin: KanteStyle.unit(4)
        text: Lang.t("Weiterhören", "Keep listening")
    }
    Repeater {
        model: list.begun
        delegate: KanteListRow {
            id: row
            required property var modelData
            objectName: "begun"
            Layout.fillWidth: true
            readonly property string origin: Begun.origin(modelData, new Date())
            text: Begun.title(modelData)
            subtitle: origin ? origin + " · " + modelData.song.title : modelData.song.title
            meta: Coming.clock(modelData.position)
            onClicked: {
                list.app.takeUp(modelData.id)
                list.played()
            }
            marker: Cover {
                implicitWidth: list.thumb
                implicitHeight: list.thumb
                app: list.app
                art: row.modelData.song.cover || null
                cut: KanteStyle.chamferSmall
            }
            trailing: KanteToolButton {
                objectName: "forget"
                display: QQC2.AbstractButton.IconOnly
                icon.name: "list-remove"
                text: Lang.t("Nicht weiterhören", "Do not keep")
                QQC2.ToolTip.text: text
                QQC2.ToolTip.visible: hovered
                onClicked: list.app.forget(row.modelData.id)
            }
        }
    }
}
