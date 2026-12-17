import QtQuick
import QtQuick.Effects
import org.kde.kirigami as Kirigami
import Kante

// An album's picture in Kante's shape (two corners cut). Asks the app for it and shows a
// framed note until it is there, or if there is none.
Item {
    id: cover

    /** The KlangApp object. */
    property var app
    /** A song's or album's `cover`; null: no picture. */
    property var art: null
    /** Width asked for, in pixels. Few sizes: each is a file of its own. */
    property int pixels: 300
    property real cut: KanteStyle.chamfer
    readonly property string url: loaded
    readonly property bool shown: picture.status === Image.Ready

    property string loaded: ""

    function ask() {
        loaded = art ? app.cover(art, pixels) : ""
    }

    // Not before the app is set as well.
    property bool complete: false
    onArtChanged: {
        if (complete) {
            ask()
        }
    }
    Component.onCompleted: {
        complete = true
        ask()
    }

    Connections {
        target: cover.app
        function onCoverReady(id, size, url) {
            if (id === cover.art && size === cover.pixels) {
                cover.loaded = url
            }
        }
        // A cover that failed may be asked for again once a new start worked.
        function onReadyChanged() {
            if (cover.app.ready && cover.loaded === "") {
                cover.ask()
            }
        }
    }

    KantePolygon {
        anchors.fill: parent
        visible: !cover.shown
        fillColor: KanteStyle.sunkenColor
        cutTopRight: cover.cut
        cutBottomLeft: cover.cut
    }
    // Only its shape counts, so it is opaque: the colours of the System look are not.
    KantePolygon {
        id: shape
        anchors.fill: parent
        visible: false
        fillColor: "black"
        cutTopRight: cover.cut
        cutBottomLeft: cover.cut
        layer.enabled: cover.shown
    }
    Kirigami.Icon {
        anchors.centerIn: parent
        visible: !cover.shown
        width: Math.min(Kirigami.Units.iconSizes.huge, parent.width / 2)
        height: width
        source: "media-album-cover"
        color: KanteStyle.mutedTextColor
        isMask: true
    }
    Image {
        id: picture
        anchors.fill: parent
        source: cover.loaded
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        visible: cover.shown
        layer.enabled: cover.shown
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: shape
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
        }
    }
}
