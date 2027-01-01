import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "albums.js" as Albums
import "playlists.js" as Lists
import "time.js" as Time
import "songs.js" as Songs

// A playlist: cover, name, comment and its songs in order. A tap on a song plays the list from
// there. One that is not read-only can be renamed, deleted (after a question) and edited per
// song: moved up or down, taken out. A smart one of one's own is renamed and deleted too, and
// its rules are edited. Any list can be played smoothed, each song leading into the next; an
// editable one has suggestions under it. Moving is a step up or down in a menu, not a drag: the
// server rewrites the list either way, and a step needs no row that follows the hand.
Item {
    id: view

    /** The KlangApp object. */
    property var app
    property string playlistId
    signal back()
    signal played()
    signal rulesWanted()

    property var playlist: ({ songs: [] })
    readonly property bool loaded: playlist.songs.length > 0
    // Smart and foreign lists are not edited, as they take no songs from `PlaylistButton`.
    readonly property bool editable: playlist.id !== undefined
        && Lists.writable(playlist, Lists.userOf(app))
    readonly property bool smart: playlist.id !== undefined
        && Lists.ownSmart(playlist, Lists.userOf(app))
    // The write that is waited for: a rename, move or removal reloads, a deletion goes back.
    // Until it ends, and the list it changed is shown again, the edits are off: places and
    // the list shown must not drift apart.
    property int writeRequest: 0
    readonly property bool idle: writeRequest === 0 && !load.running
    property bool deleting: false
    // The smoothed playing that is waited for; the player is shown once it plays.
    property int smoothRequest: 0
    // Where a moved song goes: the focus goes with it.
    property int movedTo: -1

    function send(request, deleted) {
        deleting = deleted
        writeRequest = request
    }

    function reload() {
        load.request = app.loadPlaylist(playlistId)
    }

    // A list shown anew (after an edit) stays where it was scrolled to. The list would hand
    // the focus to its first row: it stays where it was, or goes with a moved song. Under the
    // list the items are new too, so it waits on the page until the suggestions take it back.
    function show(fresh) {
        var shown = view.loaded
        var at = list.contentY
        var held = view.Window.activeFocusItem
        var keeper = isUnder(held, list.footerItem) ? view : held
        list.footerItem.note(held)
        view.playlist = fresh
        if (shown) {
            list.forceLayout()
            list.contentY = at
            list.returnToBounds()
        }
        var moved = movedTo >= 0 ? list.itemAtIndex(movedTo) : null
        movedTo = -1
        if (moved || keeper) {
            (moved || keeper).forceActiveFocus()
        }
    }

    function isUnder(item, parent) {
        for (var up = item; up; up = up.parent) {
            if (up === parent) {
                return true
            }
        }
        return false
    }

    function playFrom(index) {
        app.playFrom(Albums.ids(playlist.songs), index, "next", "welcome")
        played()
    }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real cover: KanteStyle.unit(130)
        readonly property int coverPixels: 300
    }

    KanteListView {
        id: list
        objectName: "songs"
        anchors.fill: parent
        reuseItems: true
        leftMargin: sizes.margin
        rightMargin: sizes.margin
        readonly property real inner: width - leftMargin - rightMargin
        Wheel { target: list }

        model: view.playlist.songs
        header: Head { width: list.inner }
        footer: PlaylistSuggestions {
            width: list.inner
            app: view.app
            playlistId: view.playlistId
            songs: view.playlist.songs
            active: view.editable && view.loaded
            idle: view.idle
            onAdded: function (song) {
                view.send(view.app.addToPlaylist(view.playlistId, JSON.stringify([song.id])), false)
            }
            onPlayed: view.played()
        }
        delegate: KanteListRow {
            id: row
            required property int index
            required property var modelData
            // The next song in this row gets neither the keys, the menu nor a tick.
            ListView.onPooled: {
                songMenu.close()
                add.forget()
                toPlaylist.forget()
                var held = activeFocus
                focus = false
                if (held) {
                    list.forceActiveFocus()
                }
                press.pooled()
            }
            property PressGuard press: PressGuard { target: row }
            objectName: "song"
            width: list.inner
            text: modelData.title
            subtitle: modelData.artist
            meta: Time.clock(modelData.duration)
            onClicked: {
                if (press.stale) {
                    return
                }
                Songs.tap(view.app, view.playlist.songs, index)
                view.played()
            }
            trailing: Row {
                HeartButton {
                    app: view.app
                    item: row.modelData
                }
                AddButton {
                    id: add
                    app: view.app
                    songs: [row.modelData]
                }
                PlaylistButton {
                    id: toPlaylist
                    app: view.app
                    songs: [row.modelData]
                }
                KanteToolButton {
                    objectName: "songMenuButton"
                    visible: view.editable
                    display: QQC2.AbstractButton.IconOnly
                    icon.name: "overflow-menu"
                    text: Lang.t("Mehr", "More")
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered && !songMenu.visible
                    onClicked: songMenu.open()
                    QQC2.Menu {
                        id: songMenu
                        objectName: "songMenu"
                        y: parent.height
                        KantePopupSkin { popup: songMenu }
                        KanteMenuItem {
                            objectName: "moveUp"
                            icon.name: "go-up"
                            enabled: view.idle && row.index > 0
                            text: Lang.t("Nach oben", "Move up")
                            onTriggered: {
                                view.movedTo = row.index - 1
                                view.send(view.app.movePlaylistSong(view.playlistId, row.index, view.movedTo, row.modelData.id), false)
                            }
                        }
                        KanteMenuItem {
                            objectName: "moveDown"
                            icon.name: "go-down"
                            enabled: view.idle && row.index < view.playlist.songs.length - 1
                            text: Lang.t("Nach unten", "Move down")
                            onTriggered: {
                                view.movedTo = row.index + 1
                                view.send(view.app.movePlaylistSong(view.playlistId, row.index, view.movedTo, row.modelData.id), false)
                            }
                        }
                        KanteMenuItem {
                            objectName: "removeSong"
                            enabled: view.idle
                            icon.name: "list-remove"
                            text: Lang.t("Aus Playlist entfernen", "Remove from playlist")
                            onTriggered: view.send(view.app.removeFromPlaylist(view.playlistId, row.index, row.modelData.id), false)
                        }
                    }
                }
            }
        }
    }

    LoadState {
        id: load
        app: view.app
        emptyTitle: Lang.t("Die Playlist ist leer", "The playlist is empty")
        emptyText: Lang.t("Es sind keine Songs darin.", "There are no songs in it.")
        onFinished: function (kind, outcome) {
            // An emptied playlist is `empty`, and its page is still the new one.
            if (outcome === "ok" || outcome === "empty") {
                view.show(JSON.parse(view.app.playlist))
            }
        }
    }

    Connections {
        target: view.app
        function onLoaded(id, kind, outcome, why) {
            if (id === view.smoothRequest) {
                view.smoothRequest = 0
                if (outcome === "ok") {
                    view.played()
                }
                return
            }
            if (id !== view.writeRequest) {
                return
            }
            view.writeRequest = 0
            // A refused edit (the list changed under it) shows the list as it is now.
            if (outcome !== "ok") {
                view.movedTo = -1
                load.request = view.app.loadPlaylist(view.playlistId)
                return
            }
            if (view.deleting) {
                view.back()
                return
            }
            load.request = view.app.loadPlaylist(view.playlistId)
        }
    }

    PlaylistNaming {
        id: renaming
        title: Lang.t("Playlist umbenennen", "Rename playlist")
        acceptText: Lang.t("Umbenennen", "Rename")
        onNamed: function (name) { view.send(view.app.renamePlaylist(view.playlistId, name), false) }
    }

    KanteDialog {
        id: deletion
        objectName: "deleteDialog"
        title: Lang.t("Playlist löschen?", "Delete playlist?")
        size: KanteDialog.Size.Small
        destructive: true
        standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
        acceptText: Lang.t("Löschen", "Delete")
        rejectText: Lang.t("Behalten", "Keep")
        onAccepted: view.send(view.app.deletePlaylist(view.playlistId), true)
        QQC2.Label {
            textFormat: Text.PlainText
            width: parent ? parent.width : implicitWidth
            wrapMode: Text.Wrap
            text: Lang.t("„%1“ wird vom Server gelöscht.", "“%1” is deleted from the server.")
                .arg(view.playlist.name || "")
        }
    }
    Component.onCompleted: load.request = app.loadPlaylist(playlistId)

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
                art: view.playlist.cover || null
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
                    text: view.playlist.name || ""
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "comment"
                    Layout.fillWidth: true
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    text: view.playlist.comment || ""
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "facts"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: [view.playlist.owner, Albums.spell(view.playlist.duration || 0)]
                        .filter(function (fact) { return !!fact }).join(", ")
                    color: KanteStyle.mutedTextColor
                }
            }
        }
        RowLayout {
            visible: view.editable || view.smart
            spacing: KanteStyle.unit(8)
            KanteButton {
                objectName: "rulesButton"
                visible: view.smart
                enabled: view.idle
                text: Lang.t("Regeln", "Rules")
                onClicked: view.rulesWanted()
            }
            KanteButton {
                objectName: "rename"
                enabled: view.idle
                text: Lang.t("Umbenennen", "Rename")
                onClicked: renaming.ask(view.playlist.name || "")
            }
            KanteButton {
                objectName: "delete"
                enabled: view.idle
                text: Lang.t("Löschen", "Delete")
                onClicked: deletion.open()
            }
        }
        // A flow: on a narrow window the buttons wrap.
        Flow {
            visible: view.loaded
            Layout.fillWidth: true
            spacing: KanteStyle.unit(8)
            KanteButton {
                objectName: "playAll"
                emphasis: KanteButton.Emphasis.Primary
                text: Lang.t("Abspielen", "Play")
                onClicked: view.playFrom(0)
            }
            KanteButton {
                objectName: "smooth"
                enabled: !!view.app && view.app.ready && view.app.muse && view.smoothRequest === 0
                text: view.smoothRequest === 0 ? Lang.t("Reihenfolge glätten", "Smooth order")
                    : Lang.t("Ordnet …", "Ordering …")
                Accessible.description: Lang.t("Spielt die Songs so, dass jeder in den nächsten führt; die Playlist bleibt, wie sie ist. Geordnet werden höchstens die ersten 2000.",
                                               "Plays the songs so that each leads into the next; the playlist stays as it is. At most the first 2000 are ordered.")
                QQC2.ToolTip.text: KanteStyle.tipText(Accessible.description)
                QQC2.ToolTip.visible: hovered
                onClicked: view.smoothRequest = view.app.smoothPlaylist(view.playlistId)
            }
            AddButton {
                objectName: "addAll"
                app: view.app
                songs: view.playlist.songs
            }
            PlaylistButton {
                objectName: "playlistAll"
                app: view.app
                songs: view.playlist.songs
            }
        }
        // Why the button is off: a disabled one gets no tooltip.
        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "smoothNeeds"
            visible: view.loaded && !!view.app && view.app.ready && !view.app.muse
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: KanteStyle.mutedTextColor
            text: Lang.t("Die Reihenfolge glätten braucht AudioMuse-AI.", "Smoothing the order needs AudioMuse-AI.")
        }
        Item { Layout.preferredHeight: 1 }
    }
}
