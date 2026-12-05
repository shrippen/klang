import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// What a mode shows while its load runs, when it brought nothing, and when it failed. The mode
// gives the `request` (the id a load command returned) and the words for "empty"; it shows its
// content when `phase` is "ok" (and `blank` is false). `finished` fires when the request ends, after the data
// property is set (a second time with the data if it failed for want of a player and one opens
// later); the mode may then ask the next load by setting a new `request`.
//
//   LoadState { id: load; app: page.app; emptyTitle: "…"; emptyText: "…"
//               onFinished: function (kind, outcome, reason) { … } }
//   load.request = app.loadShelf("random", 30)
ColumnLayout {
    id: load

    /** The KlangApp object. */
    property var app
    /** The id of the load that is waited for; 0: none asked yet. */
    property int request: 0
    /** "idle" (nothing asked), "loading", "ok", "empty" or "failed". (Not `state`: every Item has one.) */
    property string phase: "idle"
    /** Why the request failed; empty otherwise. */
    property string reason: ""
    /** A request is out and not yet answered. */
    readonly property bool running: phase === "loading"

    property string loadingTitle: Lang.t("Lädt …", "Loading …")
    property string failedTitle: Lang.t("Laden fehlgeschlagen", "Loading failed")
    property string emptyTitle: ""
    property string emptyText: ""
    /** The load brings nothing without AudioMuse-AI: an empty answer then names it. */
    property bool needsMuse: false
    /** The load was "ok" but the mode has nothing to show of it: the empty state shows then. */
    property bool blank: false
    /** false: the mode draws the states itself and uses only `phase`, `running`, `finished`. */
    property bool display: true

    signal finished(string kind, string outcome, string reason)

    readonly property bool museMissing: needsMuse && phase === "empty" && app && app.ready && !app.muse

    // Above the mode's stage, wherever the mode declares it: a stage drawn later would hide it.
    z: 1
    anchors.centerIn: parent
    width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
    visible: display && phase !== "idle" && (phase !== "ok" || blank)
    spacing: KanteStyle.unit(12)

    onRequestChanged: {
        phase = request > 0 ? "loading" : "idle"
        reason = ""
    }

    Connections {
        target: load.app
        function onLoaded(id, kind, outcome, why) {
            if (id !== load.request) {
                return
            }
            // Its own load taken over by a newer one of another caller: no data comes for it.
            var replaced = outcome === "replaced"
            load.phase = replaced ? "failed" : outcome
            load.reason = replaced ? Lang.t("Eine neuere Anfrage hat sie ersetzt", "A newer request replaced it") : why
            load.finished(kind, load.phase, load.reason)
        }
    }

    KanteBusyIndicator {
        Layout.alignment: Qt.AlignHCenter
        running: load.visible && load.phase === "loading"
        visible: running
    }
    KanteEmptyState {
        Layout.fillWidth: true
        visible: load.phase !== "ok" || load.blank
        title: load.phase === "loading" ? load.loadingTitle
            : load.phase === "failed" ? load.failedTitle
            : load.museMissing ? Lang.t("AudioMuse-AI fehlt", "AudioMuse-AI is missing")
            : load.emptyTitle
        text: load.phase === "loading" ? ""
            : load.phase === "failed" ? (load.reason !== "" ? load.reason : (load.app ? load.app.trouble : ""))
            : load.museMissing ? Lang.t("Ohne die Analyse von AudioMuse-AI hat dieser Modus nichts zu zeigen; richte sie in den Einstellungen ein.",
                                        "Without AudioMuse-AI's analysis this mode has nothing to show; set it up in the settings.")
            : load.emptyText
    }
}
