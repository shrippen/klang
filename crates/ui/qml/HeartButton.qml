import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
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

    objectName: "heart"
    display: QQC2.AbstractButton.IconOnly
    // Plasma's button draws no data: urls and does not tint files. So it gets an empty picture,
    // for its size, and the heart lies on top, tinted by KanteIcon.
    icon.source: Qt.resolvedUrl("blank.svg")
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

    KanteIcon {
        anchors.centerIn: parent
        width: Kirigami.Units.iconSizes.smallMedium
        height: width
        opacity: button.enabled ? 1 : 0.4
        iconSource: Qt.resolvedUrl(button.given ? "heart-filled.svg" : "heart.svg")
        color: button.given ? KanteStyle.accentTextColor : KanteStyle.textColor
    }
}
