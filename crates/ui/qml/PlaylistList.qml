import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "albums.js" as Albums

// "Playlists": the server's lists, smart ones too, one row each, and a button for a new one by
// rules. A tap opens one. While the server does not answer it is not there: the start says
// that elsewhere.
ColumnLayout {
    id: list

    /** The KlangApp object. */
    property var app
    signal picked(string id)
    signal rulesWanted()

    property var lists: []
    /** The server said which there are, none included. */
    property bool answered: false
    readonly property real thumb: KanteStyle.unit(36)

    visible: answered
    spacing: 0

    function factsOf(one) {
        var songs = Lang.t("%1 Songs", "%1 songs").arg(one.count)
        return one.duration > 0 ? songs + ", " + Albums.spell(one.duration) : songs
    }

    // In an item of its own: a layout does not take anchors.
    Item {
        Layout.preferredHeight: 0
        LoadState {
            id: load
            app: list.app
            display: false
            onFinished: function (kind, outcome) {
                list.answered = outcome === "ok" || outcome === "empty"
                list.lists = outcome === "ok" ? JSON.parse(list.app.playlists) : []
            }
        }
    }
    Component.onCompleted: load.request = app.loadPlaylists()

    // A playlist made, renamed or deleted, or with songs added, changes this list.
    Connections {
        target: list.app
        function onLoaded(id, kind, outcome, why) {
            if (kind === "toPlaylist" && outcome === "ok") {
                load.request = list.app.loadPlaylists()
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.bottomMargin: KanteStyle.unit(4)
        KanteSectionLabel {
            Layout.fillWidth: true
            text: Lang.t("Playlists", "Playlists")
        }
        KanteButton {
            objectName: "byRules"
            text: Lang.t("Nach Regeln …", "By rules …")
            onClicked: list.rulesWanted()
        }
    }
    Repeater {
        model: list.lists
        delegate: KanteListRow {
            id: row
            required property var modelData
            objectName: "playlist"
            Layout.fillWidth: true
            text: modelData.name
            subtitle: modelData.comment
            meta: list.factsOf(modelData)
            onClicked: list.picked(modelData.id)
            marker: Cover {
                implicitWidth: list.thumb
                implicitHeight: list.thumb
                app: list.app
                art: row.modelData.cover || null
                cut: KanteStyle.chamferSmall
            }
        }
    }
}
