import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "marks.js" as Marks

// One to five stars for a song, an album or an artist. A tap on the star given last takes them back;
// with the keyboard Left and Right.
Row {
    id: picker

    /** The KlangApp object. */
    property var app
    /** "song", "album" or "artist", and which: {id, rating}. */
    property string what: "song"
    property var item

    readonly property int count: 5
    readonly property real cell: KanteStyle.unit(24)
    /** From the edge to the first star as drawn, for lining it up with text. */
    readonly property real inset: (cell - Kirigami.Units.iconSizes.small) / 2
    readonly property int value: app && item ? Marks.rating(JSON.parse(app.marks), item) : 0
    // The star under the pointer: shown as if given.
    property int hovered: 0
    readonly property int lit: hovered > 0 ? hovered : value

    function rate(stars) {
        var wanted = Math.max(0, Math.min(count, stars))
        if (wanted !== value) {
            app.rate(what, item.id, wanted)
        }
    }

    objectName: "stars"
    activeFocusOnTab: true
    Keys.onLeftPressed: rate(value - 1)
    Keys.onRightPressed: rate(value + 1)
    Accessible.role: Accessible.Slider
    Accessible.name: Lang.t("Sterne: %1 von %2", "Stars: %1 of %2").arg(value).arg(count)
    Accessible.focusable: true
    Accessible.onIncreaseAction: rate(value + 1)
    Accessible.onDecreaseAction: rate(value - 1)

    Repeater {
        model: picker.count
        Item {
            id: star
            required property int index
            readonly property int number: index + 1
            readonly property bool on: number <= picker.lit

            objectName: "star"
            width: cell
            height: cell

            KanteIcon {
                anchors.centerIn: parent
                width: Kirigami.Units.iconSizes.small
                height: Kirigami.Units.iconSizes.small
                iconSource: star.on ? "favorite-favorited" : "favorite"
                color: star.on ? KanteStyle.accentTextColor : KanteStyle.mutedTextColor
            }
            Rectangle {
                visible: picker.activeFocus
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: KanteStyle.borderWidth * 2
                color: KanteStyle.focusColor
            }
            HoverHandler {
                cursorShape: Qt.PointingHandCursor
                onHoveredChanged: picker.hovered = hovered ? star.number : (picker.hovered === star.number ? 0 : picker.hovered)
            }
            TapHandler {
                gesturePolicy: TapHandler.ReleaseWithinBounds
                onTapped: picker.rate(star.number === picker.value ? 0 : star.number)
            }
        }
    }
}
