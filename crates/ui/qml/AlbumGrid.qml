import QtQuick
import QtQuick.Controls as QQC2
import Kante

// Albums as covers, three in a row or more where there is room. Asks for more when its end comes near.
GridView {
    id: grid

    /** The KlangApp object. */
    property var app
    /** For a wheel turned on something above the grid. */
    readonly property alias pager: pager
    /** Albums as the app lists them. */
    property var albums: []
    /** The line below an album's name. */
    property var captionOf: function (album) { return album.artist }

    signal picked(string id)
    signal endNear()

    readonly property int columns: Math.max(3, Math.floor((width - 2 * margin) / KanteStyle.unit(150)))
    readonly property real margin: KanteStyle.unit(20)
    readonly property real gap: KanteStyle.unit(12)

    // Rows are added and taken one by one: a new model would throw the list back to its top.
    ListModel { id: rows }
    onAlbumsChanged: {
        var same = albums.length >= rows.count
        for (var i = 0; same && i < rows.count; i++) {
            same = rows.get(i).album.id === albums[i].id
        }
        if (!same) {
            rows.clear()
        }
        for (var at = rows.count; at < albums.length; at++) {
            rows.append({ album: albums[at] })
        }
        if (!same) {
            positionViewAtBeginning()
        }
    }

    model: rows
    clip: true
    leftMargin: margin
    // The gap after the last column lies in the margin.
    rightMargin: margin - gap
    cellWidth: Math.floor((width - leftMargin - rightMargin) / columns)
    cellHeight: cellWidth + measure.implicitHeight * 2 + KanteStyle.unit(12)
    QQC2.Label { id: measure; textFormat: Text.PlainText; visible: false; text: "X" }
    // Kante's bar, wired as KanteListView does it: Kante has none for a grid.
    KanteScrollBar {
        id: bar
        parent: grid
        z: 1
        visible: overflows
        LayoutMirroring.enabled: false
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: KanteStyle.unit(10)
        viewLength: grid.height
        contentLength: grid.contentHeight
        position: grid.contentY - grid.originY

        onDragTo: function (y) {
            grid.contentY = grid.originY + bounded(y)
        }
        onPage: function (direction) {
            grid.contentY = grid.originY + bounded(position + direction * pageStep)
        }
    }
    reuseItems: true
    Wheel {
        id: pager
        target: grid
    }

    // A screen ahead, so the next albums are there before the last ones are seen.
    onContentYChanged: askMore()
    onContentHeightChanged: askMore()
    onHeightChanged: askMore()
    function askMore() {
        if (count > 0 && contentHeight - (contentY - originY) < 2 * height) {
            endNear()
        }
    }

    delegate: Item {
        id: cell
        required property var model
        width: grid.cellWidth
        height: grid.cellHeight
        // The next album in this cell does not get the keys.
        GridView.onPooled: {
            var held = tile.activeFocus
            tile.focus = false
            if (held) {
                grid.forceActiveFocus()
            }
        }
        AlbumTile {
            id: tile
            width: grid.cellWidth - grid.gap
            app: grid.app
            album: cell.model.album
            caption: grid.captionOf(cell.model.album)
            onClicked: grid.picked(cell.model.album.id)
        }
    }
}
