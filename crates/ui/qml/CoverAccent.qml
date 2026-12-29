import QtQuick
import org.kde.kirigami as Kirigami
import "theme.js" as Theme

// The strong colour of a cover, without a window: transparent while there is none (no cover,
// a grey one). Until the next cover is known the colour before stays.
//
//   art ─▶ app.cover (file) ─▶ ImageColors ─▶ colour
//   nothing within waitMs, or a picture that fails ─▶ none
QtObject {
    id: accent

    /** The KlangApp object. */
    property var app
    /** A song's or album's `cover`; null: no picture. */
    property var art: null
    /** As the player's card asks, so the file is the same. */
    property int pixels: 600
    /** How long the next cover, or the next song, is waited for. */
    property int waitMs: 4000
    property color colour: "transparent"
    // The picture whose colour is awaited; "": none, so a late look at one is dropped.
    property string awaited: ""

    function ask() {
        if (!art) {
            // Between two songs there may be none for a moment.
            gap.restart()
            return
        }
        gap.stop()
        awaited = ""
        late.restart()
        take(app.cover(art, pixels))
    }

    function take(url) {
        if (!url) {
            return
        }
        late.stop()
        awaited = url
        // The same picture again (the song before the last one) is not looked at anew.
        if (String(colors.source) === url) {
            pick()
            return
        }
        colors.source = url
        colors.update()
    }

    function pick() {
        if (!awaited) {
            return
        }
        // An empty palette: the picture could not be read, the colours are the theme's.
        var found = art && colors.palette.length > 0 && !Theme.grey(colors.highlight)
        colour = found ? colors.highlight : "transparent"
    }

    function none() {
        late.stop()
        awaited = ""
        colour = "transparent"
    }

    onArtChanged: ask()
    Component.onCompleted: ask()

    property list<QtObject> parts: [
        Kirigami.ImageColors {
            id: colors
            onPaletteChanged: accent.pick()
        },
        Connections {
            target: accent.app
            function onCoverReady(id, size, url) {
                if (id !== accent.art || size !== accent.pixels) {
                    return
                }
                if (url === "") {
                    accent.none()
                    return
                }
                accent.take(url)
            }
        },
        Timer {
            id: late
            interval: accent.waitMs
            onTriggered: accent.none()
        },
        Timer {
            id: gap
            interval: Math.min(600, accent.waitMs)
            onTriggered: accent.none()
        }
    ]
}
