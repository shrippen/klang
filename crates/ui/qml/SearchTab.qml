import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

// "Suchen": one field for songs, albums, artists and modes. While it is empty, what was
// begun and three albums to put on today, each with the reason.
TabPages {
    id: tab

    /** The window's modes: {id, de, en}. */
    property var modes: []
    signal modePicked(string id)

    property string words: ""

    /** Back to the search field, ready to type. */
    function toField() {
        home()
        fieldWanted()
    }
    signal fieldWanted()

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
            return { kind: "song", title: song.title, about: song.artist, time: Coming.clock(song.duration), cover: song.cover, data: song }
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
        app.playFrom(JSON.stringify([row.data.id]), 0, "next")
        played()
    }

    first: Component {
        ColumnLayout {
            id: page
            spacing: KanteStyle.unit(12)

            readonly property var none: ({ songs: [], albums: [], artists: [] })
            property var found: none
            readonly property var rows: tab.words === "" ? [] : tab.rowsOf(tab.words, found)

            function ask() {
                if (tab.words !== "") {
                    search.request = tab.app.find(tab.words, sizes.hits)
                }
            }

            Connections {
                target: tab
                function onFieldWanted() { field.forceActiveFocus() }
            }
            KanteTextField {
                id: field
                objectName: "words"
                Layout.fillWidth: true
                Layout.leftMargin: sizes.margin
                Layout.rightMargin: sizes.margin
                placeholderText: Lang.t("Songs, Alben, Künstler, Modi", "Songs, albums, artists, modes")
                Accessible.name: Lang.t("Suchen", "Search")
                inputMethodHints: Qt.ImhNoPredictiveText
                // Ready to type whenever its tab is opened; at first it is not in the window yet.
                Component.onCompleted: Qt.callLater(forceActiveFocus)
                onVisibleChanged: {
                    if (visible) {
                        forceActiveFocus()
                    }
                }
                onTextChanged: {
                    tab.words = text.trim()
                    page.found = page.none
                    search.request = 0
                    typing.restart()
                }
                onAccepted: {
                    typing.stop()
                    page.ask()
                }
                Keys.onEscapePressed: clear()
            }
            Timer {
                id: typing
                interval: sizes.typingMs
                onTriggered: page.ask()
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                ListView {
                    id: list
                    objectName: "hits"
                    anchors.fill: parent
                    visible: tab.words !== ""
                    clip: true
                    leftMargin: sizes.margin
                    rightMargin: sizes.margin
                    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
                    model: page.rows
                    // Modes are found without the server: how the rest stands is said below them.
                    footer: QQC2.Label {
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
                            trailing: AddButton {
                                visible: hit.modelData.kind === "song"
                                app: tab.app
                                songs: [hit.modelData.data]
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
                Flickable {
                    objectName: "start"
                    anchors.fill: parent
                    visible: tab.words === ""
                    clip: true
                    leftMargin: sizes.margin
                    rightMargin: sizes.margin
                    contentWidth: width - leftMargin - rightMargin
                    contentHeight: start.implicitHeight
                    flickableDirection: Flickable.VerticalFlick
                    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
                    ColumnLayout {
                        id: start
                        width: parent.width
                        spacing: KanteStyle.unit(20)
                        BegunList {
                            Layout.fillWidth: true
                            app: tab.app
                            onPlayed: tab.played()
                        }
                        Today { Layout.fillWidth: true }
                    }
                }
            }
        }
    }

    component Today: ColumnLayout {
        id: today
        property var picks: []
        spacing: KanteStyle.unit(10)

        function reasonOf(album) {
            switch (album.reason) {
            case "often": return Lang.t("oft gehört", "played often")
            case "longAgo": return Lang.t("lange her", "long ago")
            default: return Lang.t("kaum bekannt", "hardly known")
            }
        }

        KanteSectionLabel {
            visible: today.picks.length > 0
            Layout.fillWidth: true
            text: Lang.t("Für heute", "For today")
        }
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: load.implicitHeight
            // Not its `visible`: inside a hidden item that stays false.
            visible: load.shown !== "ok" && load.shown !== "idle"
            LoadState {
                id: load
                app: tab.app
                emptyTitle: Lang.t("Noch keine Alben", "No albums yet")
                onFinished: function (kind, outcome) {
                    today.picks = outcome === "ok" ? JSON.parse(tab.app.picks) : []
                }
            }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: 3
            columnSpacing: KanteStyle.unit(12)
            uniformCellWidths: true
            Repeater {
                model: today.picks
                delegate: AlbumTile {
                    required property var modelData
                    objectName: "pick"
                    Layout.fillWidth: true
                    Layout.preferredWidth: KanteStyle.unit(100)
                    Layout.alignment: Qt.AlignTop
                    app: tab.app
                    album: modelData
                    caption: today.reasonOf(modelData)
                    onClicked: tab.openAlbum(modelData.id)
                }
            }
        }
        Component.onCompleted: load.request = tab.app.loadPicks()
    }
}
