import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Asks a name for a playlist, a new one unless `title` and `acceptText` say otherwise;
// `named` carries it, trimmed and not empty.
KanteDialog {
    id: naming
    objectName: "playlistNaming"

    /** The name was confirmed. */
    signal named(string name)

    // Opens with `prefill` selected, so typing replaces it.
    function ask(prefill) {
        name.text = prefill
        open()
        name.forceActiveFocus()
        name.selectAll()
    }

    title: Lang.t("Neue Playlist", "New playlist")
    size: KanteDialog.Size.Small
    standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
    acceptText: Lang.t("Anlegen", "Create")
    acceptEnabled: name.text.trim() !== ""
    onAccepted: naming.named(name.text.trim())

    KanteTextField {
        id: name
        objectName: "playlistName"
        width: parent ? parent.width : implicitWidth
        placeholderText: Lang.t("Name", "Name")
        onAccepted: if (naming.acceptEnabled) { naming.accept() }
    }
}
