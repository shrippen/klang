import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante

// The line a spatial mode shows about headphones (`ModePage.earsHint`), gone without one.
// The mode places it and says which look fits there.
Rectangle {
    id: hint

    enum Look {
        // Small and centred, under a mode's controls.
        Line,
        // In the size of the words around it.
        Text,
        // A band of its own at the page's top, above the stage.
        Band
    }

    /** The ModePage. */
    required property var page
    property int look: EarsHint.Look.Line
    property alias horizontalAlignment: words.horizontalAlignment
    readonly property bool band: look === EarsHint.Look.Band
    readonly property real side: band ? page.margin : 0
    readonly property real above: band ? page.headRoom : 0
    readonly property real below: band ? Kirigami.Units.smallSpacing : 0

    objectName: "earsHint"
    visible: page.earsHint !== ""
    implicitWidth: words.implicitWidth + 2 * side
    implicitHeight: words.implicitHeight + above + below
    color: band ? KanteStyle.backgroundColor : "transparent"

    QQC2.Label {
        id: words
        textFormat: Text.PlainText
        anchors { fill: parent; leftMargin: hint.side; rightMargin: hint.side; topMargin: hint.above; bottomMargin: hint.below }
        text: hint.page.earsHint
        color: KanteStyle.mutedTextColor
        wrapMode: Text.WordWrap
        horizontalAlignment: hint.look === EarsHint.Look.Line ? Text.AlignHCenter : Text.AlignLeft

        Binding on font {
            when: hint.look !== EarsHint.Look.Text
            value: hint.band ? Kirigami.Theme.smallFont : KanteStyle.smallFont
        }
    }
}
