import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "troubles.js" as Troubles

// "Mischung": a way from one song, album or artist to another, looked over before it plays.
//
//   ← Mischung                         ← Morgendunst → Mira Holt
//   VON     [ …             ]          7 von 10 Songs
//   NACH    [ …             ]   ──▶    Morgendunst · Start          −
//   LÄNGE   [10] [20] [40]             Salzwiesen                   −
//   WEG SUCHEN MIT [AudioMuse] [Navidrome]
//              [Weg suchen]            [Ändern] [Sichern] [Abspielen]
//
// "Weg suchen mit" is offered only where Navidrome finds ways itself.
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    /** The player is the page on top: only then the keys are its. */
    property bool onTop: true
    signal back()
    signal played()

    /** Songs a way may have, both ends among them. */
    readonly property var lengths: [10, 20, 40]
    property int length: 10
    readonly property bool serverWays: !!app && JSON.parse(app.connection).serverWays === true
    /** Who is chosen to find the way: "audiomuse" or "navidrome". */
    property string choice: "audiomuse"
    /** Navidrome chosen stays so while a reconnect has yet to tell of its ways. */
    readonly property bool offered: serverWays || choice === "navidrome"
    /** Who is asked: without AudioMuse-AI Navidrome, where it is offered. */
    readonly property string by: !offered ? "audiomuse" : !app.muse ? "navidrome" : choice
    /** What the answer shown was asked by. */
    property string askedBy: "audiomuse"
    /** The way is shown in place of the two ends. */
    property bool found: false
    /** The way's length when it was asked for. */
    property int wanted: 0
    property bool same: false
    property int saveRequest: 0
    /** What became of saving; "": nothing to say. */
    property string saved: ""

    readonly property bool ready: from.picked !== null && to.picked !== null
    readonly property string title: found ? from.picked.title + " → " + to.picked.title : Lang.t("Mischung", "Mix")

    spacing: KanteStyle.unit(8)

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real formWidth: KanteStyle.unit(520)
        readonly property real thumb: KanteStyle.unit(36)
    }

    function focusFirst() {
        from.focusField()
    }
    // Another end or length: the answer on its way is no longer wanted.
    function changed() {
        load.request = 0
    }
    function ask() {
        if (!ready) {
            return
        }
        saved = ""
        wanted = length
        askedBy = by
        load.request = app.loadWay(from.picked.what, from.picked.id, to.picked.what, to.picked.id, length, by)
    }
    function show(way) {
        songs.clear()
        way.songs.forEach(function (song, index) {
            songs.append({ songId: song.id, name: song.title, artist: song.artist, art: song.cover || "",
                           place: index === 0 ? "Start" : index === way.songs.length - 1 ? Lang.t("Ziel", "End") : "" })
        })
        found = true
        play.forceActiveFocus()
    }
    function ids() {
        var list = []
        for (var i = 0; i < songs.count; i++) {
            list.push(songs.get(i).songId)
        }
        return JSON.stringify(list)
    }
    function remove(index) {
        songs.remove(index)
        saved = ""
        // The list takes the change up only after this: the rows are still the old ones.
        Qt.callLater(focusRow, Math.min(index, songs.count - 1))
    }
    function focusRow(index) {
        rows.forceLayout()
        var row = rows.itemAtIndex(index)
        if (row) {
            row.forceActiveFocus()
        }
    }

    Shortcut {
        sequence: "Escape"
        enabled: view.onTop && view.visible && !naming.opened
        onActivated: view.back()
    }

    ListModel { id: songs }

    Connections {
        target: view.app
        function onLoaded(id, kind, outcome, why) {
            if (id !== view.saveRequest) {
                return
            }
            view.saved = outcome === "ok" ? Lang.t("Als Playlist gesichert", "Saved as a playlist") : why
        }
    }

    RowLayout {
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        spacing: KanteStyle.unit(8)
        BackButton { onClicked: view.back() }
        KanteHeading {
            objectName: "mixTitle"
            Layout.fillWidth: true
            level: 2
            elide: Text.ElideRight
            text: view.title
        }
    }

    Flickable {
        id: form
        objectName: "mixForm"
        visible: !view.found
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        contentHeight: fields.implicitHeight + sizes.margin
        flickableDirection: Flickable.VerticalFlick
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        Wheel { target: form }

        ColumnLayout {
            id: fields
            x: sizes.margin
            width: Math.min(form.width - 2 * sizes.margin, sizes.formWidth)
            spacing: KanteStyle.unit(14)

            MixEnd {
                id: from
                objectName: "from"
                Layout.fillWidth: true
                app: view.app
                label: Lang.t("Von", "From")
                onPickedChanged: view.changed()
                onChosen: {
                    if (to.picked === null) {
                        to.focusField()
                        return
                    }
                    search.forceActiveFocus()
                }
            }
            MixEnd {
                id: to
                objectName: "to"
                Layout.fillWidth: true
                app: view.app
                label: Lang.t("Nach", "To")
                onPickedChanged: view.changed()
                onChosen: {
                    if (from.picked === null) {
                        from.focusField()
                        return
                    }
                    search.forceActiveFocus()
                }
            }
            ColumnLayout {
                spacing: KanteStyle.unit(4)
                KanteSectionLabel { text: Lang.t("Länge", "Length") }
                Row {
                    spacing: KanteStyle.unit(6)
                    Repeater {
                        model: view.lengths
                        KanteChip {
                            required property int modelData
                            objectName: "length " + modelData
                            text: modelData
                            Accessible.name: Lang.t(modelData + " Songs", modelData + " songs")
                            checkable: true
                            choice: true
                            checked: view.length === modelData
                            onClicked: {
                                view.length = modelData
                                view.changed()
                            }
                        }
                    }
                }
            }
            ColumnLayout {
                objectName: "wayBy"
                visible: view.offered
                Layout.fillWidth: true
                spacing: KanteStyle.unit(4)
                KanteSectionLabel { text: Lang.t("Weg suchen mit", "Find the way with") }
                Flow {
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(6)
                    Repeater {
                        model: [{ by: "audiomuse", name: "AudioMuse" }, { by: "navidrome", name: "Navidrome" }]
                        KanteChip {
                            required property var modelData
                            // Its own way is AudioMuse-AI's.
                            readonly property bool locked: modelData.by === "audiomuse" && !view.app.muse
                            objectName: "by " + modelData.by
                            text: modelData.name
                            Accessible.name: Lang.t("Weg suchen mit " + modelData.name, "Find the way with " + modelData.name)
                            enabled: !locked
                            interactive: !locked
                            opacity: locked ? KanteStyle.dimOpacity : 1
                            checkable: true
                            choice: true
                            checked: view.by === modelData.by
                            onClicked: {
                                view.choice = modelData.by
                                view.changed()
                            }
                        }
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "bySays"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    color: KanteStyle.mutedTextColor
                    // What the chosen way gives. klang cannot tell which plugin answers
                    // Navidrome, so both are named.
                    text: {
                        if (view.by !== "navidrome") {
                            return Lang.t("Jeder Song klingt ähnlich wie der davor.",
                                          "Each song sounds like the one before it.")
                        }
                        var says = Lang.t("Dein Server sucht den Weg. Mit dem Plugin Musicgraph nimmt er Songs, die oft zusammen gehört werden, mit dem von AudioMuse ähnlich klingende.",
                                          "Your server finds the way. With the Musicgraph plugin it takes songs often played together, with AudioMuse's plugin songs that sound alike.")
                        return view.app.muse ? says : says + " " + Lang.t("AudioMuse-AI ist nicht verbunden.",
                                                                          "AudioMuse-AI is not connected.")
                    }
                }
            }
            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "mixStatus"
                Layout.fillWidth: true
                visible: text !== ""
                wrapMode: Text.Wrap
                color: KanteStyle.mutedTextColor
                text: {
                    switch (load.phase) {
                    case "loading": return Lang.t("Suche Weg …", "Looking for a way …")
                    case "failed": return Lang.t("Weg suchen fehlgeschlagen: ", "Looking for a way failed: ")
                        + Troubles.told(load.reason, view.app.connection, Lang.de)
                    case "empty": return view.same
                        ? Lang.t("Beide Enden sind derselbe Song.", "Both ends are the same song.")
                        : view.askedBy === "navidrome"
                        ? Lang.t("Kein Weg gefunden: Der Server kennt keinen zwischen diesen Songs. Wähle ein anderes Ende.",
                                 "No way found: the server knows none between these songs. Choose another end.")
                        : Lang.t("Kein Weg gefunden: AudioMuse-AI kennt einen der Songs nicht. Wähle ein anderes Ende.",
                                 "No way found: AudioMuse-AI does not know one of the songs. Choose another end.")
                    default: return ""
                    }
                }
            }
            KanteButton {
                id: search
                objectName: "search"
                Layout.alignment: Qt.AlignRight
                emphasis: KanteButton.Emphasis.Primary
                enabled: view.ready && !load.running
                busy: load.running
                text: Lang.t("Weg suchen", "Find the way")
                onClicked: view.ask()
                Keys.onReturnPressed: view.ask()
            }
        }
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "mixCount"
        visible: view.found
        Layout.leftMargin: sizes.margin
        color: KanteStyle.mutedTextColor
        text: Lang.t(songs.count + " von " + view.wanted + " Songs", songs.count + " of " + view.wanted + " songs")
    }
    KanteListView {
        id: rows
        objectName: "mixSongs"
        visible: view.found
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        model: songs
        Wheel { target: rows }
        delegate: KanteListRow {
            id: row
            required property int index
            required property string songId
            required property string name
            required property string artist
            required property string place
            required property string art
            objectName: "waySong"
            // For `PlayKey`: nothing to press.
            readonly property bool actionless: true
            width: rows.rowWidth
            text: name
            subtitle: place === "" ? artist : artist + " · " + place
            marker: Cover {
                objectName: "wayCover"
                implicitWidth: sizes.thumb
                implicitHeight: sizes.thumb
                app: view.app
                art: row.art || null
                cut: KanteStyle.chamferSmall
            }
            trailing: KanteToolButton {
                objectName: "takeOut"
                icon.name: "list-remove"
                display: KanteToolButton.IconOnly
                text: Lang.t("„" + row.name + "“ herausnehmen", "Take out “" + row.name + "”")
                onClicked: view.remove(row.index)
            }
        }
    }
    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "mixSaved"
        visible: view.found && view.saved !== ""
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: KanteStyle.mutedTextColor
        text: view.saved
    }
    Flow {
        visible: view.found
        Layout.fillWidth: true
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        Layout.bottomMargin: KanteStyle.unit(12)
        layoutDirection: Qt.RightToLeft
        spacing: KanteStyle.unit(8)
        KanteButton {
            id: play
            objectName: "playWay"
            emphasis: KanteButton.Emphasis.Primary
            enabled: songs.count > 0
            text: Lang.t("Abspielen", "Play")
            onClicked: {
                view.app.playFrom(view.ids(), 0, "next", "never")
                view.played()
            }
        }
        KanteButton {
            objectName: "saveWay"
            enabled: songs.count > 0
            text: Lang.t("Als Playlist sichern", "Save as playlist")
            onClicked: naming.ask(view.title)
        }
        KanteButton {
            objectName: "changeEnds"
            text: Lang.t("Ändern", "Change")
            onClicked: {
                view.found = false
                view.changed()
                search.forceActiveFocus()
            }
        }
    }

    PlaylistNaming {
        id: naming
        onNamed: function (name) { view.saveRequest = view.app.newPlaylist(name, view.ids()) }
    }

    // Only the state of the load: the page words it itself. Held by an item of no size, as it
    // anchors itself.
    Item {
        visible: false
        LoadState {
            id: load
            app: view.app
            display: false
            onFinished: function (kind, outcome) {
                var way = JSON.parse(view.app.way)
                view.same = way.same
                if (outcome === "ok") {
                    view.show(way)
                }
            }
        }
    }
}
