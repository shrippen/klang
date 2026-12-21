import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "marks.js" as Marks

// A heart for a song, an album or an artist: outlined, filled once given.
KanteToolButton {
    id: button

    /** The KlangApp object. */
    property var app
    /** "song", "album" or "artist", and which: {id, starred}. */
    property string what: "song"
    property var item

    readonly property bool given: app && item ? Marks.starred(JSON.parse(app.marks), item) : false

    // Breeze has no filled heart.
    function heart(fill) {
        return "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 22 22'>"
            + "<path fill='" + fill + "' stroke='black' stroke-width='1.3' stroke-linejoin='round' "
            + "d='M11 18.5 4 11.2a4.2 4.2 0 0 1 0-5.9 4.1 4.1 0 0 1 5.9 0L11 6.4l1.1-1.1a4.1 4.1 0 0 1 5.9 0 4.2 4.2 0 0 1 0 5.9z'/></svg>"
    }

    objectName: "heart"
    display: QQC2.AbstractButton.IconOnly
    icon.source: heart(given ? "black" : "none")
    icon.color: given ? KanteStyle.accentTextColor : "transparent"
    text: given ? Lang.t("Aus den Favoriten nehmen", "Take out of the favourites") : Lang.t("Zu den Favoriten", "Add to the favourites")
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered
    onClicked: {
        if (given) {
            app.unstar(what, item.id)
            return
        }
        app.star(what, item.id)
    }
}
