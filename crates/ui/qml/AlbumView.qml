import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "albums.js" as Albums
import "time.js" as Time
import "booklet.js" as Credits
import "songs.js" as Songs

// An album: cover, names, and its songs by disc. A tap on a song plays the album from there.
Item {
    id: view

    /** The KlangApp object. */
    property var app
    property string albumId
    signal back()
    signal played()
    signal artistPicked(string id)

    property var album: ({ songs: [] })
    /** The notes on the album, asked once its songs are in. */
    property string notes: ""
    property int notesRequest: 0
    /** Still to be asked for: only the page on top asks, as each request replaces the last. */
    property bool notesDue: false
    /** The notes show in full. */
    property bool notesOpen: false
    /** The credits of all songs show in full. */
    property bool creditsOpen: false
    readonly property var credits: Credits.albumCredits(album.songs)
    readonly property bool manyDiscs: Albums.discs(album.songs)
    /** Room for the stars of each song beside its name. */
    readonly property bool roomy: width >= sizes.roomyFrom
    readonly property bool loaded: album.songs.length > 0

    function playFrom(index) {
        app.playFrom(Albums.ids(album.songs), index, "next", "welcome")
        played()
    }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real roomyFrom: KanteStyle.unit(560)
        readonly property real cover: KanteStyle.unit(130)
        readonly property int coverPixels: 300
        readonly property int notesLines: 4
        // Rows of credits before "more".
        readonly property int creditRows: 4
        // As wide as a track number of two digits.
        readonly property real number: KanteStyle.unit(22)
    }

    ListView {
        id: list
        objectName: "songs"
        anchors.fill: parent
        clip: true
        leftMargin: sizes.margin
        rightMargin: sizes.margin
        readonly property real inner: width - leftMargin - rightMargin
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        Wheel { target: list }

        model: view.album.songs
        header: Head { width: list.inner }
        footer: Foot { width: list.inner }
        delegate: ColumnLayout {
            id: row
            required property int index
            required property var modelData
            width: list.inner
            spacing: 0

            KanteSectionLabel {
                objectName: "disc"
                visible: view.manyDiscs && (row.index === 0
                    || Albums.disc(view.album.songs[row.index - 1]) !== Albums.disc(row.modelData))
                Layout.fillWidth: true
                Layout.topMargin: KanteStyle.unit(12)
                textFormat: Text.PlainText
                text: Albums.discName(view.album, Albums.disc(row.modelData))
            }
            QQC2.Label {
                objectName: "work"
                // Above the first song of a work.
                visible: text !== "" && (row.index === 0
                    || Albums.work(view.album.songs[row.index - 1]) !== text)
                Layout.fillWidth: true
                Layout.topMargin: KanteStyle.unit(8)
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                font.bold: true
                text: Albums.work(row.modelData)
            }
            KanteListRow {
                objectName: "song"
                Layout.fillWidth: true
                leadingText: row.modelData.track ? String(row.modelData.track) : ""
                leadingWidth: sizes.number
                text: row.modelData.title
                subtitle: row.modelData.artist !== view.album.artist ? row.modelData.artist : ""
                meta: Time.clock(row.modelData.duration)
                onClicked: {
                    Songs.tap(view.app, view.album.songs, row.index)
                    view.played()
                }
                trailing: Row {
                    StarPicker {
                        visible: view.roomy
                        anchors.verticalCenter: parent.verticalCenter
                        app: view.app
                        item: row.modelData
                    }
                    HeartButton {
                        app: view.app
                        item: row.modelData
                    }
                    AddButton {
                        app: view.app
                        songs: [row.modelData]
                    }
                    PlaylistButton {
                        app: view.app
                        songs: [row.modelData]
                    }
                }
            }
        }
    }

    LoadState {
        id: load
        app: view.app
        emptyTitle: Lang.t("Album nicht gefunden", "Album not found")
        emptyText: Lang.t("Navidrome kennt es nicht mehr.", "Navidrome no longer knows it.")
        onFinished: function (kind, outcome) {
            if (outcome === "ok") {
                view.album = JSON.parse(view.app.shelf)[0]
                view.notesDue = true
            }
        }
    }
    // No LoadState: the page is fine without its notes.
    Connections {
        target: view.app
        function onLoaded(id, kind, outcome, reason) {
            if (id !== view.notesRequest) {
                return
            }
            view.notesDue = outcome === "replaced"
            if (outcome !== "ok") {
                return
            }
            var told = JSON.parse(view.app.albumNotes)
            view.notes = told.id === view.albumId ? told.notes : ""
        }
    }
    onVisibleChanged: askNotes()
    onNotesDueChanged: askNotes()
    function askNotes() {
        if (visible && notesDue) {
            notesDue = false
            notesRequest = app.loadAlbumNotes(albumId)
        }
    }
    Component.onCompleted: load.request = app.loadAlbum(albumId)

    component Head: ColumnLayout {
        spacing: KanteStyle.unit(12)
        BackButton { onClicked: view.back() }
        RowLayout {
            visible: view.loaded
            Layout.fillWidth: true
            spacing: KanteStyle.unit(14)
            Cover {
                Layout.preferredWidth: sizes.cover
                Layout.preferredHeight: sizes.cover
                Layout.alignment: Qt.AlignTop
                app: view.app
                art: view.album.cover || null
                pixels: sizes.coverPixels
                cut: KanteStyle.chamfer * 2
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: KanteStyle.unit(4)
                KanteHeading {
                    objectName: "name"
                    Layout.fillWidth: true
                    level: 2
                    wrapMode: Text.Wrap
                    maximumLineCount: 4
                    elide: Text.ElideRight
                    text: view.album.name || ""
                }
                Flow {
                    id: names
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(12)
                    Repeater {
                        model: Albums.artists(view.album)
                        Kirigami.LinkButton {
                            required property int index
                            required property var modelData
                            objectName: index === 0 ? "artist" : "artist " + modelData.id
                            width: Math.min(implicitWidth, names.width)
                            horizontalAlignment: Text.AlignLeft
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: modelData.name
                            // Without an id there is no page to lead to.
                            enabled: !!modelData.id
                            onClicked: view.artistPicked(modelData.id)
                        }
                    }
                }
                QQC2.Label {
                    objectName: "facts"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: Albums.facts(view.album)
                    color: KanteStyle.mutedTextColor
                }
                QQC2.Label {
                    objectName: "tags"
                    Layout.fillWidth: true
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: Albums.tags(view.album)
                    color: KanteStyle.mutedTextColor
                }
                StarPicker {
                    objectName: "albumStars"
                    Layout.leftMargin: -inset
                    app: view.app
                    what: "album"
                    item: view.album
                }
            }
        }
        // A flow: on a narrow card the buttons wrap. It does not centre them, so the symbol
        // buttons are as high as "Play".
        Flow {
            visible: view.loaded
            Layout.fillWidth: true
            Layout.bottomMargin: KanteStyle.unit(8)
            spacing: KanteStyle.unit(8)
            KanteButton {
                id: play
                objectName: "playAlbum"
                emphasis: KanteButton.Emphasis.Primary
                text: Lang.t("Abspielen", "Play")
                onClicked: view.playFrom(0)
            }
            AddButton {
                objectName: "addAlbum"
                height: play.height
                app: view.app
                songs: view.album.songs
            }
            PlaylistButton {
                objectName: "playlistAlbum"
                height: play.height
                app: view.app
                songs: view.album.songs
            }
            LaterButton {
                objectName: "laterAlbum"
                height: play.height
                app: view.app
                albumId: view.albumId
            }
            RadioButton {
                objectName: "albumRadio"
                app: view.app
                what: "album"
                itemId: view.albumId
                onStarted: view.played()
            }
            HeartButton {
                objectName: "albumHeart"
                height: play.height
                app: view.app
                what: "album"
                item: view.album
            }
        }
        LongText {
            name: "notes"
            visible: text !== ""
            Layout.fillWidth: true
            Layout.bottomMargin: KanteStyle.unit(8)
            text: view.notes
            lines: sizes.notesLines
            open: view.notesOpen
            onToggled: view.notesOpen = !view.notesOpen
        }
    }
    // Below the songs; nothing if the server names nobody.
    component Foot: ColumnLayout {
        visible: view.credits.length > 0
        height: view.credits.length > 0 ? implicitHeight : 0
        spacing: KanteStyle.unit(12)

        KanteSectionLabel {
            objectName: "credits"
            Layout.fillWidth: true
            Layout.topMargin: KanteStyle.unit(16)
            text: Lang.t("Mitwirkende", "Credits")
            rule: true
        }
        Repeater {
            model: view.creditsOpen ? view.credits : view.credits.slice(0, sizes.creditRows)
            CreditRow {
                required property var modelData
                entry: modelData
                Layout.fillWidth: true
                onPicked: function (item) { view.artistPicked(item.id) }
            }
        }
        Kirigami.LinkButton {
            textFormat: Text.PlainText
            objectName: "creditsMore"
            visible: view.credits.length > sizes.creditRows
            text: view.creditsOpen ? Lang.t("weniger", "less") : Lang.t("mehr", "more")
            onClicked: view.creditsOpen = !view.creditsOpen
        }
        Item { Layout.preferredHeight: sizes.margin }
    }
}
