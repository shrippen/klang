import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "albums.js" as Albums
import "time.js" as Time

// Under a playlist: songs of the library that fit those added to it last. Six are shown; "+"
// adds one and the next moves up. More are brought than shown, and only when all of them are
// used up are new ones asked for.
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
    // The row whose "+" was used: the focus returns there once the rows are new.
    property int focusAt: -1
    readonly property var shown: fresh().slice(0, sizes.rows)

    function fresh() {
        var has = Albums.ids(songs)
        return pool.filter(function (song) { return has.indexOf(song.id) < 0 })
    }

    function check() {
        if (!active || load.running || (asked && (pool.length === 0 || fresh().length > 0))) {
            return
        }
        asked = true
        load.request = app.loadSuggestions(playlistId)
    }

    function refocus() {
        var row = rows.itemAt(Math.min(focusAt, rows.count - 1))
        focusAt = -1
        if (row) {
            row.addButton.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    onActiveChanged: check()
    onSongsChanged: {
        check()
        if (focusAt >= 0) {
            Qt.callLater(refocus)
        }
    }
    Component.onCompleted: check()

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
                return
            }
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
                        view.added(row.modelData)
                    }
                }
            }
        }
    }
}
