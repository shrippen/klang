import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "time.js" as Time

// "Suchen": the songs, albums, artists and modes for what stands in the player's search field.
// While it is empty, the start: what was begun, albums for today, heard and added lately.
TabPages {
    id: tab

    /** The window's modes: {id, de, en}. */
    property var modes: []
    signal modePicked(string id)

    /** What is looked for; "": the start. */
    property string words: ""
    /** Return was pressed: ask at once. */
    signal accepted()

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real thumb: KanteStyle.unit(36)
        /** Hits asked for, per kind. */
        readonly property int hits: 12
        /** Waits for the next letter. */
        readonly property int typingMs: 200
    }

    function modesFor(text) {
        var wanted = text.toLowerCase()
        return modes.filter(function (mode) {
            return mode.de.toLowerCase().indexOf(wanted) >= 0 || mode.en.toLowerCase().indexOf(wanted) >= 0
        })
    }

    // The hits as rows, the kinds one after the other: {kind, title, about, time, cover, data}.
    function rowsOf(text, found) {
        var rows = modesFor(text).map(function (mode) {
            return { kind: "mode", title: Lang.t(mode.de, mode.en), data: mode }
        })
        rows = rows.concat(found.artists.map(function (artist) {
            var count = artist.count === 1 ? Lang.t("1 Album", "1 album") : Lang.t("%1 Alben", "%1 albums").arg(artist.count)
            return { kind: "artist", title: artist.name, about: artist.count > 0 ? count : "", cover: artist.cover, data: artist }
        }))
        rows = rows.concat(found.albums.map(function (album) {
            return { kind: "album", title: album.name, about: album.artist, cover: album.cover, data: album }
        }))
        return rows.concat(found.songs.map(function (song) {
            return { kind: "song", title: song.title, about: song.artist, time: Time.clock(song.duration), cover: song.cover, data: song }
        }))
    }
    function nameOf(kind) {
        switch (kind) {
        case "mode": return Lang.t("Modi", "Modes")
        case "artist": return Lang.t("Künstler", "Artists")
        case "album": return Lang.t("Alben", "Albums")
        default: return Lang.t("Songs", "Songs")
        }
    }
    function pick(row) {
        switch (row.kind) {
        case "mode": return modePicked(row.data.id)
        case "artist": return openArtist(row.data.id)
        case "album": return openAlbum(row.data.id)
        }
        app.playFrom(JSON.stringify([row.data.id]), 0, "next", "welcome")
        played()
    }

    first: Component {
        Item {
            id: page

            readonly property var none: ({ songs: [], albums: [], artists: [] })
            property var found: none
            readonly property var rows: tab.words === "" ? [] : tab.rowsOf(tab.words, found)

            function ask() {
                typing.stop()
                if (tab.words !== "") {
                    search.request = tab.app.find(tab.words, sizes.hits)
                }
            }

            Connections {
                target: tab
                function onWordsChanged() {
                    page.found = page.none
                    search.request = 0
                    typing.restart()
                }
                function onAccepted() { page.ask() }
            }
            // The first words may be there before this page is.
            Component.onCompleted: ask()
            Timer {
                id: typing
                interval: sizes.typingMs
                onTriggered: page.ask()
            }

            ListView {
                id: list
                objectName: "hits"
                anchors.fill: parent
                visible: tab.words !== ""
                clip: true
                leftMargin: sizes.margin
                rightMargin: sizes.margin
                QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
                Wheel { target: list }
                model: page.rows
                // Modes are found without the server: how the rest stands is said below them.
                footer: QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "searchNote"
                    visible: page.rows.length > 0 && (search.phase === "loading" || search.phase === "failed")
                    width: list.width - list.leftMargin - list.rightMargin
                    topPadding: KanteStyle.unit(12)
                    wrapMode: Text.Wrap
                    color: KanteStyle.mutedTextColor
                    text: search.phase === "failed" ? search.failedTitle + ": " + search.reason : search.loadingTitle
                }
                delegate: ColumnLayout {
                    id: hit
                    required property int index
                    required property var modelData
                    width: list.width - list.leftMargin - list.rightMargin
                    spacing: 0
                    KanteSectionLabel {
                        visible: hit.index === 0 || page.rows[hit.index - 1].kind !== hit.modelData.kind
                        Layout.fillWidth: true
                        Layout.topMargin: hit.index === 0 ? 0 : KanteStyle.unit(14)
                        Layout.bottomMargin: KanteStyle.unit(4)
                        text: tab.nameOf(hit.modelData.kind)
                    }
                    KanteListRow {
                        objectName: "hit"
                        Layout.fillWidth: true
                        text: hit.modelData.title
                        subtitle: hit.modelData.about || ""
                        meta: hit.modelData.time || ""
                        onClicked: tab.pick(hit.modelData)
                        marker: Cover {
                            visible: hit.modelData.kind !== "mode"
                            implicitWidth: sizes.thumb
                            implicitHeight: sizes.thumb
                            app: tab.app
                            art: hit.modelData.cover || null
                            cut: KanteStyle.chamferSmall
                        }
                        trailing: Row {
                            visible: hit.modelData.kind === "song"
                            AddButton {
                                app: tab.app
                                songs: [hit.modelData.data]
                            }
                            PlaylistButton {
                                app: tab.app
                                songs: [hit.modelData.data]
                            }
                        }
                    }
                }
            }
            LoadState {
                id: search
                app: tab.app
                // Modes are found without the server.
                display: tab.words !== "" && page.rows.length === 0
                emptyTitle: Lang.t("Nichts gefunden", "Nothing found")
                onFinished: function (kind, outcome) {
                    page.found = outcome === "ok" ? JSON.parse(tab.app.found) : page.none
                }
            }
            StartView {
                anchors.fill: parent
                visible: tab.words === ""
                app: tab.app
                onPlayed: tab.played()
                onAlbumPicked: function (id) { tab.openAlbum(id) }
                onPlaylistPicked: function (id) { tab.openPlaylist(id) }
                onRulesWanted: tab.openRules("")
                onLookBackWanted: tab.openLookBack()
                onMixWanted: tab.openMix()
            }
        }
    }
}
