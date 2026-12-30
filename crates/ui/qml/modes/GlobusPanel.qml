import QtQuick
import QtQuick.Layouts
import Kante
import ".."
import "../kept.js" as Kept

// The globe's side card, the way through it for keyboard and screen reader:
//
//   find    [ words          ]        place   Nordhafen
//           Nordhafen  9 stations             Hafenfunk   MP3 · 128 kbit/s  ◄ on
//           Südland    …                      Deichwelle  AAC
//
// With nothing typed the stations kept and then every place, the busiest first; else what the
// service finds, places before stations. One tab stop in the list, the arrows walk it.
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
    readonly property var rows: !finding ? page.held.stations
        : words === "" ? page.kept.concat(page.places) : found
    // The row that gets the focus once the one dropped is gone.
    property int refocus: -1
    // What was dropped from there: while it is still listed, nothing was.
    property string dropped: ""
    // The places shown under the kept stations, and how many of those are above them.
    property var seen: null
    property int above: 0

    // Long enough that a word is typed before it is asked for.
    readonly property int typingMs: 200
    // No name is longer; thousands of words would take seconds to search.
    readonly property int mostTyped: 100
    // The words last asked for, those that failed, and those Enter came for before their hits.
    property string sent: ""
    property string failed: ""
    property string eager: ""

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

    // Sets what the list shows. A new model starts at the top; where only the kept stations
    // above the places changed, the list stays at what it showed.
    function show() {
        var browsing = finding && words === ""
        var scrolled = browsing && seen === page.places && list.contentY > list.originY
        var top = scrolled ? list.indexAt(1, list.contentY + 1) : -1
        var into = top >= 0 ? list.contentY - list.itemAtIndex(top).y : 0
        var grown = browsing ? page.kept.length - above : 0
        list.model = rows
        if (top >= 0) {
            list.positionViewAtIndex(top >= above ? top + grown : top, ListView.Beginning)
            list.contentY += into
        }
        seen = browsing ? page.places : null
        above = browsing ? page.kept.length : 0
    }
    onRowsChanged: show()
    Component.onCompleted: show()

    // A station, not a place: it has a star.
    function starred(row) {
        return !finding || row.placeId !== undefined
    }
    function isKept(row) {
        return Kept.find(page.kept, row.id) !== null
    }
    function keep(i) {
        // Only there does the row leave with its star; keys elsewhere stay there.
        var at = list.currentIndex
        var leaves = finding && words === "" && list.activeFocus
        refocus = leaves ? (at > i ? at - 1 : at) : -1
        dropped = rows[i].kept || ""
        page.keep(rows[i].id)
    }

    function about(row) {
        if (row.kept !== undefined) {
            var gone = row.gone ? page.t("Gibt es nicht mehr", "No longer exists") : ""
            return [page.t("Gemerkt", "Kept"), row.place, gone].filter(Boolean).join(" · ")
        }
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
            // The sheet lies over the card that says how the station is.
            if (page.sheet && !page.flat) {
                page.back()
            }
        } else if (row.gone) {
            return
        } else if (row.placeId === undefined) {
            page.choose(row.id, "")
        } else {
            page.choose(row.placeId, row.id)
        }
    }

    function ask() {
        typing.stop()
        if (words === "") {
            return
        }
        sent = words
        failed = ""
        request = page.app.findPlaces(words)
    }

    // Enter in the field: the first row, of hits still on their way too.
    function accept() {
        if (words === "" || hits.text === words) {
            if (rows.length > 0) {
                take(0)
            }
            return
        }
        eager = words
        if (typing.running || failed === words) {
            ask()
        }
    }

    function brought() {
        hits = JSON.parse(page.app.placeHits)
        if (eager !== "" && eager === words && hits.text === words) {
            eager = ""
            accept()
        }
    }

    Timer {
        id: typing
        interval: panel.typingMs
        onTriggered: panel.ask()
    }
    onWordsChanged: {
        eager = ""
        typing.restart()
    }
    // Shown again, e.g. after the yes: words without hits are asked for anew.
    onVisibleChanged: {
        if (!visible) {
            eager = ""
        } else if (hits.text !== words) {
            ask()
        }
    }

    Connections {
        target: panel.page.app
        function onLoaded(id, kind, outcome, reason) {
            if (id !== panel.request) {
                return
            }
            panel.request = 0
            if (reason === "no-consent") {
                panel.page.refused()
            } else if (outcome === "failed") {
                panel.failed = panel.sent
            } else {
                panel.brought()
            }
        }
    }

    // Something else chosen since: an early Enter is over.
    readonly property string chosen: page.chosen
    onChosenChanged: eager = ""
    onFindingChanged: eager = ""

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
    Keys.onEscapePressed: function (event) { event.accepted = page.back() }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: KanteStyle.unit(16)
        spacing: KanteStyle.unit(8)

        Text {
            objectName: "noVulkan"
            visible: panel.page.flat
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.defaultFont
            text: panel.page.t("Ohne Vulkan kann klang die Erdkugel nicht zeichnen. Alle Orte stehen in dieser Liste.",
                               "Without Vulkan klang cannot draw the globe. Every place is in this list.")
        }
        // Without the globe there is no card: this line says how the station is.
        Text {
            objectName: "stationState"
            visible: panel.page.flat && text !== ""
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.textColor
            font: KanteStyle.defaultFont
            text: panel.page.stateLine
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
                visible: !panel.page.flat || !panel.finding
                text: panel.page.flat ? panel.page.t("Zur Suche", "To the search") : panel.page.t("Schließen", "Close")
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
            maximumLength: panel.mostTyped
            Keys.onDownPressed: panel.focusRow(0)
            onAccepted: panel.accept()
        }
        Text {
            objectName: "nothing"
            readonly property bool broken: panel.words === panel.failed
            visible: panel.finding && panel.words !== "" && (broken || (panel.hits.text === panel.words && list.count === 0))
            Layout.fillWidth: true
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.defaultFont
            text: broken ? panel.page.t("Die Suche ist fehlgeschlagen", "The search failed")
                         : panel.page.t("Nichts gefunden", "Nothing found")
        }
        KanteListView {
            id: list
            objectName: "rows"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Wheel { target: list }
            onModelChanged: {
                // A drop that failed: the keys are not moved by a later change.
                if (panel.refocus >= 0 && !Kept.holds(panel.page.kept, panel.dropped)) {
                    Qt.callLater(panel.focusRow, panel.refocus)
                }
                panel.refocus = -1
            }
            Accessible.role: Accessible.List
            Accessible.name: panel.finding ? panel.page.t("Orte und Sender", "Places and stations")
                                           : panel.page.t("Sender des Orts", "Stations of the place")

            delegate: KanteListRow {
                id: entry
                required property var modelData
                required property int index

                width: ListView.view.rowWidth
                // Foreign words: the row writes them as plain text.
                text: modelData.name
                subtitle: panel.about(modelData)
                density: KanteListRow.Density.Comfortable
                selected: !!panel.page.listed && Kept.names(modelData, panel.page.listed.station)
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
                Keys.onPressed: function (event) {
                    var s = Kept.sKey(event)
                    if (s !== "") {
                        // Not the station on the card, also on a place.
                        if (s === "act" && panel.starred(modelData)) {
                            panel.keep(index)
                        }
                        event.accepted = true
                        return
                    }
                    event.accepted = panel.walk(event.key)
                }
                trailing: KeepButton {
                    // Not `visible` itself for the width: the row hides what has none.
                    readonly property bool wanted: panel.starred(entry.modelData)
                    visible: wanted
                    width: wanted ? implicitWidth : 0
                    kept: panel.isKept(entry.modelData)
                    // One Tab stop in the list: the star of the row the keys are on.
                    focusPolicy: entry.activeFocusOnTab ? Qt.TabFocus : Qt.NoFocus
                    onClicked: panel.keep(entry.index)
                }
            }
        }
    }
}
