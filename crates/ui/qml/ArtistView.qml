import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "albums.js" as Albums
import "comingqueue.js" as Coming

// An artist: the name, picture and biography, the popular songs, similar artists and the albums.
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    property string artistId
    signal back()
    signal albumPicked(string id)
    signal artistPicked(string id)
    signal played()

    property var artist: ({ albums: [], similar: [], top: [] })
    /** The biography shows in full. */
    property bool bioOpen: false
    spacing: KanteStyle.unit(12)

    readonly property real margin: KanteStyle.unit(20)
    readonly property real coverSize: KanteStyle.unit(110)
    readonly property int coverPixels: 300
    readonly property int bioLines: 4

    function playTop(index) {
        app.playFrom(Albums.ids(artist.top), index, "next")
        played()
    }

    BackButton {
        Layout.leftMargin: view.margin
        onClicked: view.back()
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: view.margin
        Layout.rightMargin: view.margin
        spacing: KanteStyle.unit(8)
        KanteHeading {
            objectName: "name"
            Layout.fillWidth: true
            level: 2
            wrapMode: Text.Wrap
            text: view.artist.name || ""
            visible: text !== ""
        }
        StarPicker {
            objectName: "artistStars"
            visible: !!view.artist.id
            app: view.app
            what: "artist"
            item: view.artist
        }
        RadioButton {
            objectName: "artistRadio"
            enabled: !!view.artist.id
            app: view.app
            what: "artist"
            itemId: view.artistId
            onStarted: view.played()
        }
        HeartButton {
            objectName: "artistHeart"
            visible: !!view.artist.id
            app: view.app
            what: "artist"
            item: view.artist
        }
    }
    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        AlbumGrid {
            id: grid
            objectName: "albums"
            anchors.fill: parent
            app: view.app
            albums: view.artist.albums
            header: Intro {}
            captionOf: function (album) { return album.year ? String(album.year) : "" }
            onPicked: function (id) { view.albumPicked(id) }
        }
        LoadState {
            id: load
            app: view.app
            emptyTitle: Lang.t("Keine Alben", "No albums")
            onFinished: function (kind, outcome) {
                if (outcome === "ok" || outcome === "empty") {
                    view.artist = Object.assign({ similar: [], top: [] }, JSON.parse(view.app.artist))
                }
            }
        }
    }
    Component.onCompleted: load.request = app.loadArtist(artistId)
    // Above the albums, so it scrolls away with them.
    component Intro: ColumnLayout {
        width: grid.width - grid.leftMargin - grid.rightMargin
        spacing: KanteStyle.unit(12)

        RowLayout {
            visible: !!view.artist.cover || view.artist.bio !== ""
            Layout.fillWidth: true
            spacing: KanteStyle.unit(14)
            Cover {
                objectName: "picture"
                Layout.preferredWidth: view.coverSize
                Layout.preferredHeight: view.coverSize
                Layout.alignment: Qt.AlignTop
                visible: !!view.artist.cover
                app: view.app
                art: view.artist.cover || null
                pixels: view.coverPixels
                cut: KanteStyle.chamfer * 2
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: KanteStyle.unit(4)
                QQC2.Label {
                    id: bio
                    objectName: "bio"
                    Layout.fillWidth: true
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    maximumLineCount: view.bioOpen ? 1000 : view.bioLines
                    elide: Text.ElideRight
                    text: view.artist.bio || ""
                }
                Kirigami.LinkButton {
                    objectName: "bioMore"
                    visible: bio.truncated || view.bioOpen
                    text: view.bioOpen ? Lang.t("weniger", "less") : Lang.t("mehr", "more")
                    onClicked: view.bioOpen = !view.bioOpen
                }
            }
        }

        ColumnLayout {
            visible: view.artist.top.length > 0
            Layout.fillWidth: true
            spacing: 0
            KanteSectionLabel {
                Layout.fillWidth: true
                text: Lang.t("Beliebte Songs", "Popular songs")
            }
            Repeater {
                model: view.artist.top
                KanteListRow {
                    id: row
                    required property int index
                    required property var modelData
                    objectName: "topSong"
                    Layout.fillWidth: true
                    text: modelData.title
                    subtitle: modelData.album
                    meta: Coming.clock(modelData.duration)
                    onClicked: view.playTop(index)
                    trailing: Row {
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

        ColumnLayout {
            visible: view.artist.similar.length > 0
            Layout.fillWidth: true
            spacing: KanteStyle.unit(6)
            KanteSectionLabel {
                Layout.fillWidth: true
                text: Lang.t("Ähnliche Künstler", "Similar artists")
            }
            Flow {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(6)
                Repeater {
                    model: view.artist.similar
                    KanteChip {
                        required property var modelData
                        objectName: "similar"
                        text: modelData.name
                        onClicked: view.artistPicked(modelData.id)
                    }
                }
            }
        }

        KanteSectionLabel {
            visible: view.artist.albums.length > 0
            Layout.fillWidth: true
            Layout.topMargin: KanteStyle.unit(4)
            text: Lang.t("Alben", "Albums")
        }
    }
}
