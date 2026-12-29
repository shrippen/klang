import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// One end of a way: a field that finds artists, albums and songs, or the one chosen.
//
//   VON                                 VON
//   [ mira                    ]         [▮] Morgendunst        ×
//    Mira Holt      Künstler      ──▶       Song · Sunniva Ekhorn
//    Mirabellenzeit Album
ColumnLayout {
    id: end

    /** The KlangApp object. */
    property var app
    /** "Von" or "Nach". */
    property string label
    /** {what, id, title, about, cover}; null: none yet. */
    property var picked: null
    /** One was chosen from the hits. */
    signal chosen()

    function focusField() {
        field.forceActiveFocus()
    }

    spacing: KanteStyle.unit(4)

    QtObject {
        id: sizes
        readonly property real thumb: KanteStyle.unit(36)
        /** Hits asked for, per kind. */
        readonly property int hits: 3
        /** Waits for the next letter. */
        readonly property int typingMs: 200
    }

    property var rows: []
    property int request: 0

    function rowsOf(found) {
        var artists = found.artists.map(function (artist) {
            return { what: "artist", id: artist.id, title: artist.name, about: Lang.t("Künstler", "Artist"), cover: artist.cover }
        })
        var albums = found.albums.map(function (album) {
            return { what: "album", id: album.id, title: album.name, about: Lang.t("Album · ", "Album · ") + album.artist, cover: album.cover }
        })
        var songs = found.songs.map(function (song) {
            return { what: "song", id: song.id, title: song.title, about: Lang.t("Song · ", "Song · ") + song.artist, cover: song.cover }
        })
        return artists.concat(albums, songs)
    }
    function ask() {
        typing.stop()
        var words = field.text.trim()
        if (words !== "") {
            request = app.find(words, sizes.hits)
        }
    }
    function choose(row) {
        picked = row
        field.text = ""
        chosen()
    }
    function clear() {
        picked = null
        field.forceActiveFocus()
    }

    Timer {
        id: typing
        interval: sizes.typingMs
        onTriggered: end.ask()
    }
    Connections {
        target: end.app
        function onLoaded(id, kind, outcome) {
            if (id !== end.request) {
                return
            }
            end.request = 0
            end.rows = outcome === "ok" ? end.rowsOf(JSON.parse(end.app.found)) : []
            note.nothing = outcome === "empty"
            note.failed = outcome === "failed"
        }
    }

    KanteSectionLabel {
        Layout.fillWidth: true
        text: end.label
    }
    KanteListRow {
        id: choice
        objectName: "picked"
        Layout.fillWidth: true
        visible: end.picked !== null
        text: end.picked ? end.picked.title : ""
        subtitle: end.picked ? end.picked.about : ""
        onClicked: end.clear()
        marker: Cover {
            objectName: "pickedCover"
            implicitWidth: sizes.thumb
            implicitHeight: sizes.thumb
            app: end.app
            art: end.picked ? end.picked.cover : null
            cut: KanteStyle.chamferSmall
        }
        trailing: KanteToolButton {
            objectName: "clearEnd"
            icon.name: "edit-clear"
            display: KanteToolButton.IconOnly
            text: Lang.t(end.label + ": ändern", end.label + ": change")
            onClicked: end.clear()
        }
    }
    KanteTextField {
        id: field
        objectName: "endField"
        Layout.fillWidth: true
        visible: end.picked === null
        placeholderText: Lang.t("Song, Album oder Künstler", "Song, album or artist")
        Accessible.name: end.label
        onTextEdited: {
            end.rows = []
            end.request = 0
            note.nothing = false
            note.failed = false
            typing.restart()
        }
        onAccepted: {
            if (end.rows.length > 0) {
                end.choose(end.rows[0])
                return
            }
            end.ask()
        }
        Keys.onDownPressed: {
            var first = hits.itemAt(0)
            if (first) {
                first.forceActiveFocus()
            }
        }
    }
    Repeater {
        id: hits
        model: end.picked === null && field.text !== "" ? end.rows : []
        KanteListRow {
            id: hit
            required property int index
            required property var modelData
            objectName: "endHit"
            Layout.fillWidth: true
            text: modelData.title
            subtitle: modelData.about
            onClicked: end.choose(modelData)
            marker: Cover {
                objectName: "hitCover"
                implicitWidth: sizes.thumb
                implicitHeight: sizes.thumb
                app: end.app
                art: hit.modelData.cover || null
                cut: KanteStyle.chamferSmall
            }
            Keys.onDownPressed: {
                var next = hits.itemAt(index + 1)
                if (next) {
                    next.forceActiveFocus()
                }
            }
            Keys.onUpPressed: {
                var before = hits.itemAt(index - 1)
                if (before) {
                    before.forceActiveFocus()
                    return
                }
                field.forceActiveFocus()
            }
        }
    }
    KanteSectionLabel {
        id: note
        objectName: "endNote"
        property bool nothing: false
        property bool failed: false
        Layout.fillWidth: true
        visible: end.picked === null && field.text !== "" && (nothing || failed)
        text: failed ? Lang.t("Suche fehlgeschlagen", "Search failed") : Lang.t("Nichts gefunden", "Nothing found")
    }
}
