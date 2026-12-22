import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Where nothing is looked for: what was begun, three albums to put on today, each with the
// reason, what was heard and added lately, and the playlists.
//
//   broad:  Weiterhören │ Für heute      narrow: one below the other
//           Zuletzt gehört
//           Neu dabei
Flickable {
    id: start

    /** The KlangApp object. */
    property var app
    /** Songs were put on. */
    signal played()
    signal albumPicked(string id)
    signal playlistPicked(string id)

    property var picks: []
    property var lately: ({ heard: [], added: [] })
    property var later: []

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        /** From here on two blocks stand side by side. */
        readonly property real broad: KanteStyle.unit(620)
        readonly property real todayWidth: KanteStyle.unit(380)
        /** Albums asked for per strip: as many as a very wide window shows. */
        readonly property int strip: 12
    }
    readonly property bool broad: contentWidth >= sizes.broad

    objectName: "start"
    clip: true
    leftMargin: sizes.margin
    rightMargin: sizes.margin
    bottomMargin: sizes.margin
    contentWidth: width - leftMargin - rightMargin
    contentHeight: blocks.implicitHeight
    flickableDirection: Flickable.VerticalFlick
    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

    function reasonOf(album) {
        switch (album.reason) {
        case "often": return Lang.t("oft gehört", "played often")
        case "longAgo": return Lang.t("lange her", "long ago")
        default: return Lang.t("kaum bekannt", "hardly known")
        }
    }

    // What was heard lately changes with what plays. The server counts a song when the next one
    // begins: asked a little later, it has.
    readonly property int settleMs: 2000
    readonly property string playing: {
        var song = app ? JSON.parse(app.status).song : null
        return song ? song.id : ""
    }
    onPlayingChanged: settle.restart()
    Timer {
        id: settle
        interval: start.settleMs
        onTriggered: start.refresh()
    }
    function refresh() {
        if (visible && !recent.running) {
            recent.request = app.loadLately(sizes.strip)
        }
        if (visible && !laterLoad.running) {
            laterLoad.request = app.loadLater()
        }
    }
    onVisibleChanged: refresh()
    Component.onCompleted: {
        today.request = app.loadPicks()
        refresh()
    }

    LoadState {
        id: recent
        app: start.app
        // The albums for today say it already when the server does not answer.
        display: false
        onFinished: function (kind, outcome) {
            if (outcome === "ok") {
                start.lately = JSON.parse(start.app.lately)
            }
        }
    }

    LoadState {
        id: laterLoad
        app: start.app
        display: false
        onFinished: function (kind, outcome) {
            start.later = outcome === "ok" ? JSON.parse(start.app.later) : []
        }
    }

    GridLayout {
        id: blocks
        width: start.contentWidth
        columns: start.broad ? 2 : 1
        columnSpacing: KanteStyle.unit(28)
        rowSpacing: KanteStyle.unit(20)

        BegunList {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            app: start.app
            onPlayed: start.played()
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.maximumWidth: start.broad ? sizes.todayWidth : -1
            Layout.alignment: Qt.AlignTop | Qt.AlignLeft
            spacing: KanteStyle.unit(10)
            AlbumStrip {
                objectName: "today"
                Layout.fillWidth: true
                app: start.app
                title: Lang.t("Für heute", "For today")
                albums: start.picks
                captionOf: start.reasonOf
                onPicked: function (id) { start.albumPicked(id) }
            }
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: today.implicitHeight
                // Not its `visible`: inside a hidden item that stays false.
                visible: today.shown !== "ok" && today.shown !== "idle"
                LoadState {
                    id: today
                    app: start.app
                    emptyTitle: Lang.t("Noch keine Alben", "No albums yet")
                    onFinished: function (kind, outcome) {
                        start.picks = outcome === "ok" ? JSON.parse(start.app.picks) : []
                    }
                }
            }
        }
        AlbumStrip {
            objectName: "later"
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            app: start.app
            title: Lang.t("Später hören", "Listen later")
            albums: start.later
            onPicked: function (id) { start.albumPicked(id) }
        }
        AlbumStrip {
            objectName: "heard"
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            app: start.app
            title: Lang.t("Zuletzt gehört", "Heard lately")
            albums: start.lately.heard
            onPicked: function (id) { start.albumPicked(id) }
        }
        AlbumStrip {
            objectName: "added"
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            app: start.app
            title: Lang.t("Neu dabei", "New here")
            albums: start.lately.added
            onPicked: function (id) { start.albumPicked(id) }
        }
        PlaylistList {
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            app: start.app
            onPicked: function (id) { start.playlistPicked(id) }
        }
    }
}
