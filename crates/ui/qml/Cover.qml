import QtQuick
import QtQuick.Effects
import org.kde.kirigami as Kirigami
import Kante

// An album's picture in Kante's shape (two corners cut). Asks the app for it and shows a
// framed note until it is there, or if there is none. No picture pops in: a loaded one fades in
// over the note or over the picture before it; only one from the cache is there at once.
//
//   art changes ── the old one stays ──▶ the new one fades in over it ──▶ the old one goes
//                  (none to come: it fades out to the note)
Item {
    id: cover

    /** The KlangApp object. */
    property var app
    /** A song's or album's `cover`; null: no picture. */
    property var art: null
    /** Width asked for, in pixels. Few sizes: each is a file of its own. */
    property int pixels: 300
    property real cut: KanteStyle.chamfer
    /** The sign shown until a picture is there, or if there is none. */
    property string note: "media-album-cover"
    readonly property string url: loaded
    /** The picture of `art` is fully there. */
    readonly property bool shown: arrived === 1
    /** How much of it is there, 0 to 1. */
    readonly property real arrived: picture.status === Image.Ready ? picture.opacity : 0

    /** What happens to the old picture when `art` changes: stays for the new, or leaves. */
    enum Change { Blend, AtOnce }
    property int change: Cover.Change.Blend
    /** Off while nobody sees it: a picture is there as soon as it is loaded. */
    property bool fades: true

    property string loaded: ""
    // The old picture and the fades, only while one gives way to another.
    property var blend: null
    // Set while `loaded` changes: what the picture says meanwhile is looked at afterwards.
    property bool taking: false
    readonly property bool holding: blend !== null && blend.status === Image.Ready
    readonly property int soft: !fades || !KanteStyle.motion || Kirigami.Units.longDuration === 0 ? 0
        : (KanteStyle.active ? KanteStyle.durationSlow : Kirigami.Units.longDuration)

    function ask() {
        // Mostly there, the picture now is the one to keep.
        if (change === Cover.Change.Blend && arrived > 0 && (arrived >= 0.5 || !holding)) {
            drop()
            blend = passing.createObject(pictures, { source: loaded })
        }
        if (change === Cover.Change.AtOnce) {
            drop()
        }
        take(art ? app.cover(art, pixels) : "")
        if (!art) {
            leave()
        }
    }

    function take(url) {
        if (blend) {
            blend.go.stop()
            blend.come.stop()
            blend.opacity = 1
        }
        taking = true
        picture.opacity = 0
        loaded = url
        taking = false
        if (picture.status !== Image.Ready) {
            return
        }
        // From the cache: with no old picture it is simply there.
        if (!holding) {
            picture.opacity = 1
            drop()
            return
        }
        fade()
    }

    function fade() {
        if (soft === 0) {
            picture.opacity = 1
            drop()
            return
        }
        if (!blend) {
            blend = passing.createObject(pictures)
        }
        blend.come.start()
    }

    // No picture comes: the old one fades to the note.
    function leave() {
        if (!blend) {
            return
        }
        if (soft === 0) {
            drop()
            return
        }
        blend.go.start()
    }

    function drop() {
        if (blend) {
            blend.visible = false
            blend.destroy()
            blend = null
        }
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
            if (id !== cover.art || size !== cover.pixels) {
                return
            }
            cover.take(url)
            if (url === "") {
                cover.leave()
            }
        }
        // A cover that failed may be asked for again once a new start worked.
        function onReadyChanged() {
            if (cover.app.ready && cover.loaded === "") {
                cover.ask()
            }
        }
    }

    // The note lies under the pictures until one covers it.
    readonly property bool covered: shown || (holding && blend.opacity === 1)

    KantePolygon {
        anchors.fill: parent
        visible: !cover.covered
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
        layer.enabled: pictures.visible
    }
    Kirigami.Icon {
        objectName: "coverNote"
        anchors.centerIn: parent
        visible: !cover.covered
        width: Math.min(Kirigami.Units.iconSizes.huge, parent.width / 2)
        height: width
        source: cover.note
        color: KanteStyle.mutedTextColor
        isMask: true
    }
    Item {
        id: pictures
        anchors.fill: parent
        visible: picture.status === Image.Ready || cover.holding
        layer.enabled: visible
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: shape
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
        }

        Image {
            id: picture
            anchors.fill: parent
            source: cover.loaded
            asynchronous: true
            fillMode: Image.PreserveAspectCrop
            onStatusChanged: {
                if (cover.taking) {
                    return
                }
                if (status === Image.Ready) {
                    cover.fade()
                } else if (status === Image.Error) {
                    cover.leave()
                }
            }
        }
    }

    Component {
        id: passing
        Image {
            id: old
            objectName: "before"
            // Under the new one.
            z: -1
            anchors.fill: parent
            fillMode: Image.PreserveAspectCrop

            property NumberAnimation come: NumberAnimation {
                target: picture
                property: "opacity"
                from: 0
                to: 1
                duration: cover.soft
                onFinished: cover.drop()
            }
            property NumberAnimation go: NumberAnimation {
                target: old
                property: "opacity"
                to: 0
                duration: cover.soft
                onFinished: cover.drop()
            }
            // A cover that failed before is never told again: the old one does not stay.
            Timer {
                interval: 4000
                running: cover.loaded === ""
                onTriggered: cover.leave()
            }
        }
    }
}
