import QtQuick
import Kante
import "lang.js" as Lang

// After a put on replaced a queue: says so and offers to bring it back, as long as the
// player says it can (`status.undo`, 30 s).
KanteToast {
    id: toast

    /** The KlangApp object. */
    property var app
    /** {kind, count, named}: what would come back, or null. */
    readonly property var undo: app ? JSON.parse(app.status).undo || null : null

    objectName: "undoToast"
    kind: KanteToast.Kind.Info
    life: 0
    title: name(undo)
    text: Lang.t("Warteschlange ersetzt", "Queue replaced")
    actionText: Lang.t("Rückgängig", "Undo")

    function name(what) {
        if (!what) {
            return ""
        }
        if (what.kind === "songs") {
            return Lang.t(what.count + " Songs", what.count + " songs")
        }
        return what.named ? (what.kind === "album" ? what.named.album : what.named.title) : ""
    }

    // Set, not bound: the action hides it, which would end a binding.
    onUndoChanged: shown = undo !== null
    Component.onCompleted: shown = undo !== null
    onActionTriggered: app.undo()
}
