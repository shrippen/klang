import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Every other mode, one tap away: a list, in columns where there is room. While an internet
// radio is on, in two groups, those it plays on under first:
//
//   cells  [heading][gap] [mode][mode] [mode][gap] [heading][gap] [mode] …
//           a row of its own                        the next group
GridView {
    id: tab

    /** {id, de, en} in the order shown. */
    property var modes: []
    /** The id of the open one, marked. */
    property string current
    signal picked(string id)

    /** See `PlayerPage.staying`. */
    property string staying: "null"
    // `staying` as shown: the list does not move under the pointer.
    property string shown: "null"
    onStayingChanged: follow()
    function follow() {
        if (!pointer.hovered) {
            shown = staying
        }
    }

    // The mode whose row has the keys.
    property string held
    // The cells as JSON: a change of it alone makes the rows anew.
    readonly property string layout: JSON.stringify(cells(JSON.parse(shown), columns))
    onLayoutChanged: rebuild()
    Component.onCompleted: {
        follow()
        rebuild()
    }

    // {…mode}, {heading} or {} (a gap).
    function cells(plays, across) {
        if (!plays) {
            return modes
        }
        var out = []
        var group = function (heading, members) {
            if (members.length === 0) {
                return
            }
            out.push({ heading: heading })
            while (out.length % across !== 0) {
                out.push({})
            }
            out.push.apply(out, members)
            while (out.length % across !== 0) {
                out.push({})
            }
        }
        var on = function (mode) { return plays.indexOf(mode.id) >= 0 }
        group("plays", modes.filter(on))
        group("stops", modes.filter(function (mode) { return !on(mode) }))
        return out
    }

    // The keys stay with their mode, the view where it was.
    function rebuild() {
        var id = held
        var at = contentY - originY
        var next = JSON.parse(layout)
        model = next
        forceLayout()
        contentY = originY + Math.max(0, Math.min(at, contentHeight - height))
        var index = next.findIndex(function (cell) { return id && cell.id === id })
        if (index < 0) {
            return
        }
        currentIndex = index
        forceLayout()
        currentItem.forceActiveFocus(Qt.OtherFocusReason)
    }

    // The arrows step from mode to mode, past headings and gaps.
    function step(by) {
        var index = currentIndex + by
        while (index >= 0 && index < count) {
            if (model[index].id) {
                currentIndex = index
                currentItem.forceActiveFocus(Qt.TabFocusReason)
                // With the first row, its heading.
                if (index < 2 * columns) {
                    positionViewAtBeginning()
                }
                return
            }
            // Up or down into the gap of a short row: to that row's last mode.
            if (Math.abs(by) > 1 && !model[index].heading && !model[index - index % columns].heading) {
                by = -1
                index += by
                by = 0
            }
            index += by || -1
        }
    }
    Keys.onPressed: function (event) {
        var by = { [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -columns, [Qt.Key_Down]: columns }[event.key]
        if (shown === "null" || by === undefined || event.modifiers & Qt.ControlModifier) {
            return
        }
        event.accepted = true
        step(by)
    }

    HoverHandler {
        id: pointer
        parent: tab
        onHoveredChanged: tab.follow()
    }

    // The headings lie over their rows of gaps.
    component Heading: KanteSectionLabel {
        required property string group
        readonly property int cell: tab.model ? tab.model.findIndex(function (one) { return one.heading === group }) : -1
        parent: tab.contentItem
        visible: cell >= 0
        y: Math.floor(cell / tab.columns) * tab.cellHeight
        width: tab.width - 2 * tab.margin
        height: tab.cellHeight
        verticalAlignment: Text.AlignBottom
        bottomPadding: KanteStyle.unit(6)
        Accessible.role: Accessible.Heading
    }
    Heading {
        objectName: "stationPlaysOn"
        group: "plays"
        text: Lang.t("Sender läuft weiter", "The station plays on")
    }
    Heading {
        objectName: "stationInterrupted"
        group: "stops"
        text: Lang.t("Unterbricht den Sender", "Interrupts the station")
    }

    readonly property real margin: KanteStyle.unit(20)
    readonly property real gap: KanteStyle.unit(20)
    readonly property int columns: Math.max(1, Math.floor((width - 2 * margin) / KanteStyle.unit(220)))

    objectName: "modes"
    clip: true
    leftMargin: margin
    // The gap after the last column lies in the margin.
    rightMargin: margin - gap
    cellWidth: Math.floor((width - leftMargin - rightMargin) / columns)
    cellHeight: KanteStyle.unit(40)
    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
    // The arrows move its current row.
    Wheel {
        target: tab
        keys: false
    }

    delegate: KanteListRow {
        required property var modelData
        required property int index
        width: tab.cellWidth - tab.gap
        visible: !!modelData.id
        text: modelData.id ? Lang.t(modelData.de, modelData.en) : ""
        selected: modelData.id === tab.current
        onClicked: tab.picked(modelData.id)
        onActiveFocusChanged: {
            if (activeFocus) {
                tab.held = modelData.id || ""
                // In groups the arrows step from the row that has the keys.
                if (tab.shown !== "null") {
                    tab.currentIndex = index
                }
            } else if (tab.held === modelData.id) {
                tab.held = ""
            }
        }
    }
}
