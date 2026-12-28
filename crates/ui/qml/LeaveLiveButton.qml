import QtQuick
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

// The way out of an internet radio: to the queue if one waits, else it just ends.
KanteButton {
    id: button

    /** The KlangApp object. */
    property var app

    readonly property bool waits: !!app && Coming.waiting(JSON.parse(app.queue))

    objectName: "leaveLive"
    text: waits ? Lang.t("Zurück zur Warteschlange", "Back to the queue") : Lang.t("Sender beenden", "Stop the station")
    onClicked: app.leaveLive()
}
