import QtQuick
import QtQuick.Layouts
import Kante
import "../lang.js" as Lang
import "../radio.js" as Radio
import "../kept.js" as Kept

// The place and its station: what plays where, to the next or the one before, and all of them.
KanteCard {
    id: card

    required property var page
    readonly property alias placeText: placeName.text
    readonly property alias stationText: stationName.text
    readonly property string line: stationName.text === "" ? "" : stationName.text + " · " + aboutText.text

    // Opaque: names lie on the picture beneath.
    color: KanteStyle.backgroundColor
    implicitHeight: lines.implicitHeight + 2 * KanteStyle.unit(16)
    height: implicitHeight

    // Clicks and the wheel end here, not on the globe beneath.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: function (event) { event.accepted = true }
    }

    ColumnLayout {
        id: lines
        anchors.fill: parent
        anchors.margins: KanteStyle.unit(16)
        spacing: KanteStyle.unit(4)

        KanteHeading {
            id: placeName
            objectName: "placeName"
            Layout.fillWidth: true
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: card.page.named[card.page.held.id] ? card.page.named[card.page.held.id].name : ""
        }
        Text {
            id: stationName
            objectName: "stationName"
            Layout.fillWidth: true
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: KanteStyle.textColor
            font: KanteStyle.defaultFont
            text: {
                var station = card.page.station
                var listed = card.page.listed
                return !station ? "" : listed && listed.station === station.id ? listed.name : station.name
            }
        }
        Text {
            id: aboutText
            objectName: "aboutStation"
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.defaultFont
            text: card.about()
        }
        Flow {
            Layout.fillWidth: true
            spacing: KanteStyle.unit(8)
            KanteButton {
                objectName: "previousStation"
                text: card.page.t("Voriger Sender", "Previous station")
                enabled: card.page.held.stations.length > 1
                onClicked: card.page.step(-1)
            }
            KanteButton {
                objectName: "nextStation"
                text: card.page.t("Nächster Sender", "Next station")
                enabled: card.page.held.stations.length > 1
                onClicked: card.page.step(1)
            }
            KanteButton {
                readonly property bool kept: !!card.page.station
                    && Kept.find(card.page.kept, card.page.station.id) !== null

                objectName: "keep"
                icon.name: kept ? "starred-symbolic" : "non-starred-symbolic"
                text: kept ? card.page.t("Gemerkt", "Kept") : card.page.t("Merken", "Keep")
                enabled: !!card.page.station
                onClicked: card.page.keep(card.page.station.id)
            }
            KanteButton {
                objectName: "allStations"
                text: card.page.t("Alle Sender", "All stations")
                onClicked: card.page.showPlace()
            }
        }
    }

    // "3 of 12", what the station's connection says, and that it is not encrypted.
    function about() {
        var station = page.station
        if (!station) {
            return ""
        }
        var words = [page.t("%1 von %2", "%1 of %2").replace("%1", page.index + 1).replace("%2", page.held.stations.length)]
        var states = {
            connecting: page.t("Verbinde …", "Connecting …"),
            buffering: page.t("Puffert …", "Buffering …"),
            retrying: page.t("Verbindung wird neu versucht", "Trying to connect again"),
            failed: page.t("Sender nicht abspielbar", "Station cannot be played")
        }
        var listed = page.listed
        if (page.silent) {
            words.push(page.t("Kein Sender dieses Orts spielt", "No station of this place plays"))
        } else if (listed && listed.station === station.id && states[listed.state]) {
            var why = Radio.reason(listed.why, Lang.de)
            words.push(states[listed.state] + (why ? " (" + why + ")" : ""))
        }
        if (!station.secure) {
            words.push(page.t("unverschlüsselt", "not encrypted"))
        }
        return words.join(" · ")
    }
}
