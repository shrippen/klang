import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "radio.js" as Radio

// How the internet radio is: "Buffering …", why it failed, and the way to try again. It keeps
// its height in every state: nothing below moves.
//
//   Beside:  state …………… [retry]        the miniplayer
//   Below:   state ……………………………        "Jetzt": the way out belongs to it
//            [retry] [way out]
GridLayout {
    id: line

    /** The KlangApp object. */
    property var app
    /** `status.onAir`, or null. */
    property var air: null

    /** Where the buttons stand; `Below` brings the way out of the station with it. */
    enum Buttons { Beside, Below }
    property int buttons: AirLine.Buttons.Beside

    readonly property bool failed: !!air && air.state === "failed"
    readonly property bool below: buttons === AirLine.Buttons.Below

    columns: below ? 1 : 2
    columnSpacing: KanteStyle.unit(8)
    rowSpacing: KanteStyle.unit(4)

    FontMetrics { id: words; font: text.font }

    QQC2.Label {
        id: text
        objectName: "airState"
        Layout.fillWidth: true
        // Two lines: a reason is that long on a narrow card.
        Layout.preferredHeight: Math.max(2 * Math.ceil(words.height), line.below ? 0 : retry.implicitHeight)
        text: line.air ? Radio.state(line.air, Lang.de) : ""
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        color: line.failed ? KanteStyle.negativeTextColor : KanteStyle.mutedTextColor
    }
    RowLayout {
        Layout.alignment: line.below ? Qt.AlignHCenter : Qt.AlignRight
        // Also without "Try again" beside it: as high as with it.
        Layout.preferredHeight: line.below ? Math.max(retry.implicitHeight, out.implicitHeight) : -1
        spacing: KanteStyle.unit(8)

        KanteButton {
            id: retry
            objectName: "retry"
            visible: line.failed
            text: Lang.t("Erneut versuchen", "Try again")
            onClicked: line.app.resume()
        }
        LeaveLiveButton {
            id: out
            visible: line.below
            app: line.app
        }
    }
}
