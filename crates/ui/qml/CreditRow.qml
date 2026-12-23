import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Kante

// One role and who it was, every name with an id a link. A row of booklet.js:
//
//   PRODUCER
//   Cy Moss  Ada Quill (2, 5)
ColumnLayout {
    id: row

    /** {key, label, items: [{text, kind, id}]}. */
    property var entry
    signal picked(var item)

    objectName: "row " + entry.key
    spacing: KanteStyle.unit(2)

    KanteSectionLabel {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        text: row.entry.label
    }
    Flow {
        id: links
        Layout.fillWidth: true
        spacing: KanteStyle.unit(12)
        Repeater {
            model: row.entry.items
            delegate: Kirigami.LinkButton {
                required property var modelData
                objectName: "link " + modelData.kind + " " + modelData.id
                // A long name or list of tracks wraps.
                width: links.width > 0 ? Math.min(implicitWidth, links.width) : implicitWidth
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: modelData.text
                // Plain text where there is no page to lead to.
                enabled: modelData.kind !== ""
                onClicked: row.picked(modelData)
            }
        }
    }
}
