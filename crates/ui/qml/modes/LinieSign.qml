import QtQuick
import QtQuick.Layouts
import Kante
import "../time.js" as Time
import "../lang.js" as Lang
import "../radio.js" as Radio

// The departure sign: amber on black. The next stop and how long to it, the terminus and how
// many stops are left.
//
//   NÄCHSTER HALT  Slow Light · Noor Abendroth            in 3:12
//   ENDSTATION     03:14 · 7 Halte
Rectangle {
    id: sign

    /** The Linie page. */
    required property var host

    // With "repeat one" the next stop is the song playing again.
    readonly property var again: host.looping ? host.stops.find(function (s) { return s.key === host.current }) || null : null
    readonly property var next: again || host.ahead.find(function (s) { return !s.broken }) || null
    // Seconds to it.
    readonly property real wait: again ? host.songLength - host.position : next ? next.start - host.position : 0
    readonly property color amber: KanteStyle.stageLabelColor("yellow")
    readonly property bool narrow: host.narrow

    color: KanteStyle.stageColor
    implicitHeight: lines.implicitHeight + KanteStyle.unit(24)

    component Words: Text {
        color: sign.amber
        textFormat: Text.PlainText
        font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize * 1.25, true)
        elide: Text.ElideRight
    }
    component Head: Words {
        opacity: 0.65
        font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize * 0.9, true)
        Layout.preferredWidth: sign.narrow ? -1 : KanteStyle.unit(150)
    }

    GridLayout {
        id: lines
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: sign.host.margin }
        columns: sign.narrow ? 2 : 3
        columnSpacing: KanteStyle.unit(16)
        rowSpacing: KanteStyle.unit(4)

        Head {
            text: sign.host.t("NÄCHSTER HALT", "NEXT STOP")
        }
        Words {
            objectName: "signNext"
            Layout.fillWidth: true
            Layout.row: sign.narrow ? 1 : 0
            Layout.column: sign.narrow ? 0 : 1
            Layout.columnSpan: sign.narrow ? 2 : 1
            text: sign.host.onStation ? sign.host.t("Ein Sender %1: der Zug wartet", "A station %1: the train waits")
                    .arg(Radio.is(sign.host.heard.air, Lang.de))
                : sign.next ? sign.next.title + " · " + sign.next.artist + (sign.again ? sign.host.t(" (noch einmal)", " (again)") : "")
                : sign.host.t("keiner mehr: Endstation", "none: end of the line")
        }
        Words {
            objectName: "signIn"
            Layout.row: 0
            Layout.column: sign.narrow ? 1 : 2
            Layout.alignment: Qt.AlignRight
            visible: !sign.host.onStation && sign.next !== null && sign.host.current >= 0
            text: visible ? "in " + Time.clock(sign.wait / sign.host.pace) : ""
        }
        Head {
            Layout.row: sign.narrow ? 2 : 1
            Layout.column: 0
            text: sign.host.t("ENDSTATION", "TERMINUS")
        }
        Words {
            objectName: "signEnd"
            Layout.row: sign.narrow ? 2 : 1
            Layout.column: 1
            Layout.fillWidth: true
            text: sign.host.clockAt(sign.host.endT) + " · " + sign.host.ahead.length
                + (sign.host.ahead.length === 1 ? sign.host.t(" Halt", " stop") : sign.host.t(" Halte", " stops"))
        }
    }
}
