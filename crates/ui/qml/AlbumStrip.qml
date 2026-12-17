import QtQuick
import QtQuick.Layouts
import Kante

// A named row of albums, as many as fit. Empty, it is not there.
ColumnLayout {
    id: strip

    /** The KlangApp object. */
    property var app
    property string title
    property var albums: []
    /** The line below an album's name. */
    property var captionOf: function (album) { return album.artist }
    /** Never fewer: they get smaller instead. */
    property int fewest: 3
    signal picked(string id)

    readonly property real gap: KanteStyle.unit(12)
    readonly property int columns: Math.max(fewest, Math.floor((width + gap) / (KanteStyle.unit(140) + gap)))

    visible: albums.length > 0
    spacing: KanteStyle.unit(10)

    KanteSectionLabel {
        Layout.fillWidth: true
        text: strip.title
    }
    GridLayout {
        Layout.fillWidth: true
        columns: strip.columns
        columnSpacing: strip.gap
        uniformCellWidths: true
        Repeater {
            model: strip.albums.slice(0, strip.columns)
            delegate: AlbumTile {
                required property var modelData
                objectName: "pick"
                Layout.fillWidth: true
                Layout.preferredWidth: KanteStyle.unit(100)
                Layout.alignment: Qt.AlignTop
                app: strip.app
                album: modelData
                caption: strip.captionOf(modelData)
                onClicked: strip.picked(modelData.id)
            }
        }
        // Fewer albums than columns: they keep the size of the others.
        Repeater {
            model: Math.max(0, strip.columns - strip.albums.length)
            delegate: Item {
                Layout.fillWidth: true
                Layout.preferredWidth: KanteStyle.unit(100)
            }
        }
    }
}
