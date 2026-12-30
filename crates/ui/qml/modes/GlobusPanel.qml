import QtQuick
import QtQuick.Layouts
import Kante
import ".."

// The globe's side card, the way through it for keyboard and screen reader:
//
//   find    [ words          ]        place   Nordhafen
//           Nordhafen  9 stations             Hafenfunk   MP3 · 128 kbit/s  ◄ on
//           Südland    …                      Deichwelle  AAC
//
// With nothing typed every place, the busiest first; else what the service finds, places
// before stations. One tab stop in the list, the arrows walk it.
KanteCard {
    id: panel

    required property var page
    readonly property bool finding: page.panel === "find"

    // What was last asked and what came of it.
    property int request: 0
    property var hits: ({ text: "", places: [], stations: [] })
    readonly property string words: field.text.trim()
    readonly property var found: hits.text !== words ? [] : hits.places
        .map(function (id) { return page.named[id] })
        .filter(function (p) { return p !== undefined })
        .concat(hits.stations)
    readonly property var rows: !finding ? page.held.stations : words === "" ? page.places : found

    // Long enough that a word is typed before it is asked for.
    readonly property int typingMs: 200

    color: KanteStyle.backgroundColor

    // Into the field, or onto the station that is on.
    function enter() {
        if (finding) {
            field.forceActiveFocus()
            field.selectAll()
            return
        }
        focusRow(page.index)
    }

    function focusRow(i) {
        if (list.count === 0) {
            return
        }
        list.currentIndex = Math.max(0, Math.min(list.count - 1, i))
        list.positionViewAtIndex(list.currentIndex, ListView.Contain)
        list.forceLayout()
        list.currentItem.forceActiveFocus()
    }

    // The arrows and their like in the list; above its top lies the field.
    function walk(key) {
        var page_ = Math.max(1, Math.floor(list.height / list.currentItem.height) - 1)
        var to = {}
        to[Qt.Key_Up] = list.currentIndex - 1
        to[Qt.Key_Down] = list.currentIndex + 1
        to[Qt.Key_PageUp] = list.currentIndex - page_
        to[Qt.Key_PageDown] = list.currentIndex + page_
        to[Qt.Key_Home] = 0
        to[Qt.Key_End] = list.count - 1
        if (to[key] === undefined) {
            return false
        }
        if (key === Qt.Key_Up && list.currentIndex === 0 && finding) {
            field.forceActiveFocus()
        } else {
            focusRow(to[key])
        }
        return true
    }

    // "AAC · 96 kbit/s · not encrypted"
    function quality(station) {
        var parts = [station.codec]
        if (station.bitrate > 0) {
            parts.push(station.bitrate + " kbit/s")
        }
        if (!station.secure) {
            parts.push(page.t("unverschlüsselt", "not encrypted"))
        }
        return parts.filter(Boolean).join(" · ")
    }

    function about(row) {
        if (!finding) {
            return quality(row)
        }
        if (row.placeId === undefined) {
            return row.stations === 1 ? page.t("1 Sender", "1 station")
                : page.t("%1 Sender", "%1 stations").replace("%1", row.stations)
        }
        var place = page.named[row.placeId]
        return (place ? place.name + " · " : "") + quality(row)
    }

    function take(i) {
        var row = rows[i]
        if (!finding) {
            page.pick(i)
        } else if (row.placeId === undefined) {
            page.choose(row.id, "")
        } else {
            page.choose(row.placeId, row.id)
        }
    }

    Timer {
        id: typing
        interval: panel.typingMs
        onTriggered: {
            if (panel.words !== "") {
                panel.request = panel.page.app.findPlaces(panel.words)
            }
        }
    }
    onWordsChanged: typing.restart()

    Connections {
        target: panel.page.app
        function onLoaded(id, kind, outcome, reason) {
            if (id !== panel.request) {
                return
            }
            panel.request = 0
            if (reason === "no-consent") {
                panel.page.refused()
            } else if (outcome !== "failed") {
                panel.hits = JSON.parse(panel.page.app.placeHits)
            }
        }
    }

    // Clicks and the wheel end here, not on the globe beneath.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: function (event) { event.accepted = true }
    }

    // What the list does not use must not turn the globe.
    Keys.onPressed: function (event) {
        var globe = [Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down, Qt.Key_Plus, Qt.Key_Equal, Qt.Key_Minus,
                     Qt.Key_PageUp, Qt.Key_PageDown, Qt.Key_Return, Qt.Key_Enter]
        event.accepted = globe.indexOf(event.key) >= 0
    }
    Keys.onEscapePressed: page.back()

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: KanteStyle.unit(16)
        spacing: KanteStyle.unit(8)

        Text {
            objectName: "noVulkan"
            visible: !panel.page.vulkan
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.defaultFont
            text: panel.page.t("Ohne Vulkan kann klang die Erdkugel nicht zeichnen. Alle Orte stehen in dieser Liste.",
                               "Without Vulkan klang cannot draw the globe. Every place is in this list.")
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: KanteStyle.unit(8)
            KanteHeading {
                Layout.fillWidth: true
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: panel.finding ? panel.page.t("Suchen", "Search")
                    : panel.page.named[panel.page.held.id] ? panel.page.named[panel.page.held.id].name : ""
            }
            KanteButton {
                objectName: "closePanel"
                visible: panel.page.vulkan || !panel.finding
                text: panel.page.vulkan ? panel.page.t("Schließen", "Close") : panel.page.t("Zur Suche", "To the search")
                onClicked: panel.page.back()
            }
        }
        KanteTextField {
            id: field
            objectName: "words"
            visible: panel.finding
            Layout.fillWidth: true
            placeholderText: panel.page.t("Ort, Land oder Sender", "Place, country or station")
            Accessible.name: panel.page.t("Ort, Land oder Sender suchen", "Search for a place, country or station")
            inputMethodHints: Qt.ImhNoPredictiveText
            Keys.onDownPressed: panel.focusRow(0)
            onAccepted: {
                if (list.count > 0) {
                    panel.take(0)
                }
            }
        }
        Text {
            objectName: "nothing"
            visible: panel.finding && panel.words !== "" && panel.hits.text === panel.words && list.count === 0
            Layout.fillWidth: true
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.defaultFont
            text: panel.page.t("Nichts gefunden", "Nothing found")
        }
        KanteListView {
            id: list
            objectName: "rows"
            Layout.fillWidth: true
            Layout.fillHeight: true
            model: panel.rows
            Wheel { target: list }
            Accessible.role: Accessible.List
            Accessible.name: panel.finding ? panel.page.t("Orte und Sender", "Places and stations")
                                           : panel.page.t("Sender des Orts", "Stations of the place")

            delegate: KanteListRow {
                required property var modelData
                required property int index

                width: ListView.view.rowWidth
                // Foreign words: the row writes them as plain text.
                text: modelData.name
                subtitle: panel.about(modelData)
                density: KanteListRow.Density.Comfortable
                selected: !panel.finding && !!panel.page.listed && panel.page.listed.station === modelData.id
                activeFocusOnTab: index === ListView.view.currentIndex
                onActiveFocusChanged: {
                    if (activeFocus) {
                        ListView.view.currentIndex = index
                    }
                }
                Accessible.role: Accessible.ListItem
                Accessible.name: text + ", " + subtitle
                Accessible.onPressAction: panel.take(index)
                onClicked: panel.take(index)
                Keys.onEnterPressed: panel.take(index)
                Keys.onPressed: function (event) { event.accepted = panel.walk(event.key) }
            }
        }
    }
}
