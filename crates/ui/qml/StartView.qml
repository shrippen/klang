import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "lookback.js" as Back

// Where nothing is looked for: what was begun, three albums to put on today, each with the
// reason, what was heard and added lately, often heard albums not heard for long, and the
// playlists.
//
//   broad:  Weiterhören │ Für heute      narrow: one below the other
//           Zuletzt gehört
//           Neu dabei
//           Lange nicht gehört
//           Playlists, Rückblick
Flickable {
    id: start

    /** The KlangApp object. */
    property var app
    /** Songs were put on. */
    signal played()
    signal albumPicked(string id)
    signal playlistPicked(string id)
    signal rulesWanted()
    signal lookBackWanted()
    signal mixWanted()

    property var picks: []
    property var lately: ({ heard: [], added: [] })
    property var later: []
    property var unheard: []
    /** What was heard on this day of earlier years, as `onDay`. */
    property var onDay: []
    /** One sentence on the last 30 days; "": nothing heard. */
    property string lookBack: ""

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        /** From here on two blocks stand side by side. */
        readonly property real broad: KanteStyle.unit(620)
        readonly property real todayWidth: KanteStyle.unit(380)
        /** Albums asked for per strip: as many as a very wide window shows. */
        readonly property int strip: 12
        readonly property int daysPerMonth: 30
        readonly property int monthsPerYear: 12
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
    Wheel { target: start }

    function reasonOf(album) {
        switch (album.reason) {
        case "often": return Lang.t("oft gehört", "played often")
        case "longAgo": return Lang.t("lange her", "long ago")
        default: return Lang.t("kaum bekannt", "hardly known")
        }
    }

    // "Artist · 8 months ago": how long ago an album was last heard, from its `lastDays`.
    function agoOf(album) {
        var months = Math.floor(album.lastDays / sizes.daysPerMonth)
        var years = Math.floor(months / sizes.monthsPerYear)
        var ago
        if (years > 0) {
            ago = years === 1 ? Lang.t("vor 1 Jahr", "1 year ago")
                              : Lang.t("vor " + years + " Jahren", years + " years ago")
        } else if (months === 1) {
            ago = Lang.t("vor 1 Monat", "1 month ago")
        } else {
            ago = Lang.t("vor " + months + " Monaten", months + " months ago")
        }
        return album.artist ? album.artist + " · " + ago : ago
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
    // Not after each song: it reads the whole log. It names no song, so no album is asked.
    function lookAgain() {
        if (visible && !backLoad.running) {
            var span = Back.span("month", new Date())
            backLoad.request = app.loadHeard(span.from, span.to, 0)
        }
    }
    // Earlier years do not change: asked once a calendar day and connection. A connection
    // begins with "checking" (a new one, another server). An answer that may hold more
    // (`partial`) is shown, and asked again the next time the page is seen.
    property string dayAsked: ""
    // `app.connection` as it was at the request.
    property string askedAt: ""
    // A new connection began while the request ran: its answer is the old one's.
    property bool stale: false
    function recall() {
        if (!visible || dayLoad.running) {
            return
        }
        var day = Back.isoDay(new Date())
        if (Back.recalled.app === app && Back.recalled.key === day) {
            onDay = JSON.parse(app.onDay).days
            return
        }
        dayAsked = day
        askedAt = app.connection
        stale = false
        dayLoad.request = app.loadOnDay(JSON.stringify(Back.sameDay(new Date())), sizes.strip)
    }
    Connections {
        target: start.app
        function onConnectionChanged() {
            if ((JSON.parse(start.app.connection).navidrome || {}).state === "checking") {
                Back.recalled.key = ""
                start.stale = dayLoad.running
            }
            start.recall()
        }
    }
    onVisibleChanged: {
        refresh()
        lookAgain()
        recall()
    }
    Component.onCompleted: {
        today.request = app.loadPicks()
        old.request = app.loadUnheard(sizes.strip)
        refresh()
        lookAgain()
        recall()
    }

    LoadState {
        id: dayLoad
        app: start.app
        // A part of its own: it says nothing when there is nothing.
        display: false
        onFinished: function (kind, outcome) {
            var answered = outcome === "ok" || outcome === "empty"
            var said = answered ? JSON.parse(start.app.onDay) : { days: [], partial: false }
            start.onDay = said.days
            // What failed or may hold more is asked once again at once if the connection
            // changed meanwhile.
            var unfinished = outcome === "failed" || said.partial
            if (start.stale || (unfinished && start.app.connection !== start.askedAt)) {
                start.recall()
            } else if (answered && !said.partial) {
                Back.recalled = { app: start.app, key: start.dayAsked }
            }
        }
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

    LoadState {
        id: backLoad
        app: start.app
        display: false
        onFinished: function (kind, outcome) {
            start.lookBack = outcome === "ok" ? Back.sentence(JSON.parse(start.app.heard), Lang.t(true, false)) : ""
        }
    }

    LoadState {
        id: old
        app: start.app
        // A row of its own: it says nothing when there is nothing or the server fails.
        display: false
        onFinished: function (kind, outcome) {
            start.unheard = outcome === "ok" ? JSON.parse(start.app.unheard) : []
        }
    }

    GridLayout {
        id: blocks
        width: start.contentWidth
        columns: start.broad ? 2 : 1
        columnSpacing: KanteStyle.unit(28)
        rowSpacing: KanteStyle.unit(20)

        // Without AudioMuse-AI or ways by listening habits there is no way to look for.
        KanteListRow {
            objectName: "mixRow"
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            visible: !!start.app && (start.app.muse || JSON.parse(start.app.connection).habitWays === true)
            text: Lang.t("Mischung", "Mix")
            subtitle: Lang.t("Ein Weg von einem Song zum anderen", "A way from one song to another")
            overflow: KanteListRow.Overflow.Wrap
            trailing: KanteIcon {
                width: KanteStyle.unit(16)
                height: width
                iconSource: "go-next"
                color: KanteStyle.mutedTextColor
            }
            onClicked: start.mixWanted()
        }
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
        // A row of albums per year, newest first; no rows, no room.
        Repeater {
            model: start.onDay
            delegate: AlbumStrip {
                required property var modelData
                required property int index
                objectName: "onDay" + index
                Layout.columnSpan: blocks.columns
                Layout.fillWidth: true
                app: start.app
                title: Lang.t("An diesem Tag %1", "On this day %1").arg(new Date(modelData.from * 1000).getFullYear())
                albums: modelData.albums
                onPicked: function (id) { start.albumPicked(id) }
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
        AlbumStrip {
            objectName: "unheard"
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            app: start.app
            title: Lang.t("Lange nicht gehört", "Not heard for long")
            albums: start.unheard
            captionOf: start.agoOf
            onPicked: function (id) { start.albumPicked(id) }
        }
        PlaylistList {
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            app: start.app
            onPicked: function (id) { start.playlistPicked(id) }
            onRulesWanted: start.rulesWanted()
        }
        KanteListRow {
            objectName: "lookBackRow"
            Layout.columnSpan: blocks.columns
            Layout.fillWidth: true
            visible: start.lookBack !== ""
            text: Lang.t("Rückblick", "Looking back")
            subtitle: start.lookBack
            overflow: KanteListRow.Overflow.Wrap
            trailing: KanteIcon {
                width: KanteStyle.unit(16)
                height: width
                iconSource: "go-next"
                color: KanteStyle.mutedTextColor
            }
            onClicked: start.lookBackWanted()
        }
    }
}
