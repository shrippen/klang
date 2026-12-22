import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "albums.js" as Albums

// Puts songs into one of the person's playlists, or into a new one; a tick says so, as nothing
// else on the page changes. Smart and foreign playlists are left out: the server refuses them.
KanteToolButton {
    id: button

    /** The KlangApp object. */
    property var app
    property var songs: []

    /** The playlists the menu offers, as `playlists` has them. */
    property var lists: []
    // The loads that are waited for: the playlists, and the write.
    property int listRequest: 0
    property int writeRequest: 0

    readonly property string user: {
        var navidrome = app ? JSON.parse(app.settings).navidrome : null
        return navidrome && navidrome.user ? navidrome.user : ""
    }

    // Without the owner or the user in the data, the server's `readonly` is all there is.
    function writable(list) {
        return !list.readonly && (user === "" || !list.owner || list.owner === user)
    }

    function addTo(id) {
        writeRequest = app.addToPlaylist(id, Albums.ids(songs))
    }

    function makeNew(name) {
        writeRequest = app.newPlaylist(name, Albums.ids(songs))
    }

    objectName: "toPlaylist"
    display: QQC2.AbstractButton.IconOnly
    icon.name: told.running ? "checkmark" : "list-add"
    text: told.running ? Lang.t("Hinzugefügt", "Added") : Lang.t("Zu Playlist hinzufügen", "Add to playlist")
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered && !menu.visible
    onClicked: {
        // What an earlier open found may be out of date, and a failed load must not show it.
        lists = []
        listRequest = app.loadPlaylists()
        menu.open()
    }
    Timer { id: told; interval: 1500 }

    Connections {
        target: button.app
        function onLoaded(id, kind, outcome, why) {
            if (id === button.listRequest && outcome === "ok") {
                button.lists = JSON.parse(button.app.playlists).filter(button.writable)
            }
            if (id === button.writeRequest && outcome === "ok") {
                told.restart()
            }
        }
    }

    QQC2.Menu {
        id: menu
        objectName: "playlistMenu"
        y: button.height
        KantePopupSkin { popup: menu }
        Instantiator {
            model: button.lists
            delegate: KanteMenuItem {
                required property var modelData
                objectName: "playlistItem"
                text: modelData.name
                onTriggered: button.addTo(modelData.id)
            }
            onObjectAdded: function (index, object) { menu.insertItem(index, object) }
            onObjectRemoved: function (index, object) { menu.removeItem(object) }
        }
        KanteMenuItem {
            objectName: "playlistNew"
            icon.name: "list-add"
            text: Lang.t("Neue Playlist…", "New playlist…")
            onTriggered: {
                name.text = ""
                naming.open()
                name.forceActiveFocus()
            }
        }
    }

    KanteDialog {
        id: naming
        objectName: "playlistNaming"
        title: Lang.t("Neue Playlist", "New playlist")
        size: KanteDialog.Size.Small
        standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
        acceptText: Lang.t("Anlegen", "Create")
        acceptEnabled: name.text.trim() !== ""
        onAccepted: button.makeNew(name.text.trim())

        KanteTextField {
            id: name
            objectName: "playlistName"
            width: parent ? parent.width : implicitWidth
            placeholderText: Lang.t("Name", "Name")
            onAccepted: if (naming.acceptEnabled) { naming.accept() }
        }
    }
}
