import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "albums.js" as Albums
import "time.js" as Time

// Under a playlist: songs of the library that fit those added to it last. Six are shown; "+"
// adds one and the next moves up. More are brought than shown, and only when all of them are
// used up are new ones asked for. After a failure, or an answer without AudioMuse-AI, the next
// occasion asks again: shown again, reloaded, AudioMuse-AI or the connection come.
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    property string playlistId
    /** The playlist's songs: none of them is suggested. */
    property var songs: []
    /** Shown at all: the list takes songs and has some to go by. */
    property bool active: false
    /** No write is on its way. */
    property bool idle: true

    signal added(var song)
    signal played()

    property var pool: []
    property bool asked: false
    // The last answer is none to keep: it failed, or AudioMuse-AI was missing.
    property bool stale: false
    // The row whose "+" was used and its song: the focus returns there once the rows are new.
    property int focusAt: -1
    property string addedId
    // The song and control that had the focus as the list was about to change.
    property var spot: null
    readonly property var shown: fresh().slice(0, sizes.rows)

    function fresh() {
        var has = songs.map(function (song) { return song.id })
        return pool.filter(function (song) { return has.indexOf(song.id) < 0 })
    }

    function check() {
        var usedUp = pool.length > 0 && fresh().length === 0
        if (!active || load.running || (asked && !stale && !usedUp)) {
            return
        }
        asked = true
        stale = false
        load.request = app.loadSuggestions(playlistId)
    }

    // Nobody else has taken the focus: it is nowhere or on one of the items around this one.
    function focusFree() {
        var held = view.Window.activeFocusItem
        for (var item = view; item; item = item.parent) {
            if (item === held) {
                return true
            }
        }
        return !held
    }

    function rowOf(songId) {
        for (var i = 0; i < rows.count; i++) {
            if (rows.itemAt(i).modelData.id === songId) {
                return rows.itemAt(i)
            }
        }
        return null
    }

    // Called before the list changes, with the item that has the focus.
    function note(held) {
        spot = null
        for (var up = held; up; up = up.parent) {
            for (var i = 0; i < rows.count; i++) {
                if (rows.itemAt(i) === up) {
                    spot = { song: up.modelData.id, control: held.objectName }
                }
            }
        }
    }

    // Back to the same control of the same song. On to the next "+" only where the focus was
    // on what added the song: elsewhere the space bar would add one nobody chose.
    function refocus() {
        var row = spot ? rowOf(spot.song) : null
        var target = row ? row.control(spot.control) : null
        var onAdded = !spot || (spot.song === addedId && spot.control !== "heart")
        if (!row && focusAt >= 0 && onAdded) {
            var next = rows.itemAt(Math.min(focusAt, rows.count - 1))
            target = next ? next.addButton : null
        }
        spot = null
        focusAt = -1
        if (target && view.visible && focusFree()) {
            target.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    onActiveChanged: check()
    onSongsChanged: {
        check()
        if (focusAt >= 0 || spot) {
            Qt.callLater(refocus)
        }
    }
    onVisibleChanged: {
        if (visible) {
            check()
        }
    }
    Component.onCompleted: check()

    Connections {
        target: view.app
        function onMuseChanged() {
            if (view.app.muse) {
                view.check()
            }
        }
        function onReadyChanged() {
            if (view.app.ready) {
                view.check()
            }
        }
    }

    visible: active
    spacing: 0

    QtObject {
        id: sizes
        readonly property int rows: 6
    }

    KanteSectionLabel {
        Layout.topMargin: KanteStyle.unit(20)
        Layout.bottomMargin: KanteStyle.unit(6)
        text: Lang.t("Vorschläge", "Suggestions")
    }

    LoadState {
        id: load
        app: view.app
        anchors.centerIn: undefined
        Layout.alignment: Qt.AlignHCenter
        needsMuse: true
        museText: Lang.t("Ohne die Analyse von AudioMuse-AI gibt es keine Vorschläge.",
                         "Without AudioMuse-AI's analysis there are no suggestions.")
        emptyTitle: Lang.t("Keine Vorschläge", "No suggestions")
        emptyText: Lang.t("In der Sammlung passt nichts weiter dazu.", "Nothing else in the library fits.")
        onFinished: function (kind, outcome) {
            if (outcome !== "ok" && outcome !== "empty") {
                view.stale = true
                return
            }
            view.stale = !view.app.muse
            var told = JSON.parse(view.app.suggestions)
            if (told.id === view.playlistId) {
                view.pool = told.songs
            }
        }
    }

    Repeater {
        id: rows
        model: view.shown
        delegate: KanteListRow {
            id: row
            required property int index
            required property var modelData
            readonly property Item addButton: add
            function control(name) {
                return name === add.objectName ? add : (name === heart.objectName ? heart : row)
            }
            objectName: "suggestion"
            Layout.fillWidth: true
            text: modelData.title
            subtitle: modelData.artist
            meta: Time.clock(modelData.duration)
            onClicked: {
                view.app.playFrom(Albums.ids(view.shown), index, "next", "welcome")
                view.played()
            }
            trailing: Row {
                HeartButton {
                    id: heart
                    app: view.app
                    item: row.modelData
                }
                KanteToolButton {
                    id: add
                    objectName: "suggestionAdd"
                    enabled: view.idle
                    display: QQC2.AbstractButton.IconOnly
                    icon.name: "list-add"
                    text: Lang.t("Zur Playlist hinzufügen", "Add to this playlist")
                    Accessible.name: text + ": " + row.modelData.title
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    onClicked: {
                        view.focusAt = row.index
                        view.addedId = row.modelData.id
                        view.added(row.modelData)
                    }
                }
            }
        }
    }
}
