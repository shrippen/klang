import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "albums.js" as Albums

// Puts songs at the end of the queue; a tick says so, as nothing else on the page changes.
KanteToolButton {
    id: button

    /** The KlangApp object. */
    property var app
    property var songs: []

    /** Takes the tick away: the button is about other songs now. */
    function forget() {
        told.stop()
    }

    objectName: "add"
    display: QQC2.AbstractButton.IconOnly
    icon.name: told.running ? "checkmark" : "media-playlist-append"
    text: told.running ? Lang.t("Angehängt", "Added") : Lang.t("An die Warteschlange hängen", "Add to the queue")
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered
    onClicked: {
        app.queueAdd(Albums.ids(songs), "end")
        told.restart()
    }
    Timer { id: told; interval: 1500 }
}
