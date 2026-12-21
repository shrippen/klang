import QtQuick
import Kante
import "lang.js" as Lang

// A radio that stays near an album or an artist; only where AudioMuse-AI can say what is near.
KanteButton {
    id: button

    /** The KlangApp object. */
    property var app
    /** "album" or "artist". */
    property string what
    property string itemId
    signal started()

    objectName: "radio"
    visible: !!app && app.muse
    icon.name: "media-playlist-shuffle"
    text: Lang.t("Radio dazu", "Radio")
    onClicked: {
        app.radio(what, itemId)
        started()
    }
}
