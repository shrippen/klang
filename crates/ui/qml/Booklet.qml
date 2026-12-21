import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "booklet.js" as Rows

// The booklet of a song: who made it, every name a link to more of theirs.
//
//   ‹ Back
//   Title
//   ARTISTS      Ada Quill  Bo Vale
//   ALBUM        Neon
//   PRODUCER     Cy Moss
//   YEAR         2019  2010s
Item {
    id: view

    /** The KlangApp object. */
    property var app
    /** The song as the app lists it. */
    property var song: ({})
    signal back()
    signal artistPicked(string id)
    signal albumPicked(string id)
    signal decadePicked(int from)

    readonly property var rows: Rows.rows(song)

    function open(item) {
        if (item.kind === "artist") {
            artistPicked(item.id)
        } else if (item.kind === "album") {
            albumPicked(item.id)
        } else if (item.kind === "decade") {
            decadePicked(parseInt(item.id))
        }
    }

    readonly property real margin: KanteStyle.unit(20)

    Flickable {
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: column.implicitHeight + 2 * view.margin
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

        ColumnLayout {
            id: column
            x: view.margin
            width: parent.width - 2 * view.margin
            spacing: KanteStyle.unit(12)

            BackButton { onClicked: view.back() }
            KanteHeading {
                objectName: "title"
                Layout.fillWidth: true
                level: 2
                wrapMode: Text.Wrap
                text: view.song.title || ""
            }
            Repeater {
                model: view.rows
                delegate: ColumnLayout {
                    id: row
                    required property var modelData
                    objectName: "row " + modelData.key
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(2)

                    KanteSectionLabel {
                        Layout.fillWidth: true
                        text: row.modelData.label
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: KanteStyle.unit(12)
                        Repeater {
                            model: row.modelData.items
                            delegate: Kirigami.LinkButton {
                                id: entry
                                required property var modelData
                                objectName: "link " + modelData.kind + " " + modelData.id
                                text: modelData.text
                                // Plain text where there is no page to lead to.
                                enabled: modelData.kind !== ""
                                onClicked: view.open(modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
