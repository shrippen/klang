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
    /** The station is paused or failed: nothing to play on. */
    property bool stationStands: false
    /** The command palette is open over the list. */
    property bool covered: false
    // `staying` as shown: the list does not move under the pointer, nor under the palette, which
    // gives the keys back to the very row that had them.
    property string shown: "null"
    onStayingChanged: follow()
    onCoveredChanged: {
        arrange()
        follow()
    }
    function follow() {
        if (!pointer.hovered && !covered) {
            shown = staying
        }
    }

    // The mode whose row had the keys last.
    property string held
    // The cells as JSON: a change of it alone makes the rows anew.
    readonly property string layout: JSON.stringify(cells(JSON.parse(shown), columns))
    onLayoutChanged: rebuild()
    Component.onCompleted: {
        arrange()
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

    // The keys stay with their mode, the view where it was. They are only taken where the list
    // has them: with the palette, the settings or another window in front, the row is just the
    // one they come back to.
    function rebuild() {
        var keys = activeFocus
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
        if (keys) {
            currentItem.forceActiveFocus(Qt.OtherFocusReason)
            return
        }
        // The view made this row its own focus: only its place is to be put back.
        contentY = originY + Math.max(0, Math.min(at, contentHeight - height))
    }

    // The arrows go from mode to mode, past headings and gaps. The next one, `way` 1 or -1:
    function along(way) {
        for (var i = currentIndex + way; i >= 0 && i < count; i += way) {
            if (model[i].id) {
                return i
            }
        }
        return -1
    }
    // In the next row with modes, up or down: the same column, else that row's last.
    function across(way) {
        var column = currentIndex % columns
        for (var row = currentIndex - column + way * columns; row >= 0 && row < count; row += way * columns) {
            for (var i = Math.min(row + column, count - 1); i >= row; i--) {
                if (model[i].id) {
                    return i
                }
            }
        }
        return -1
    }
    function step(index) {
        if (index < 0) {
            return
        }
        currentIndex = index
        currentItem.forceActiveFocus(Qt.TabFocusReason)
        // With the first row, its heading.
        if (index < 2 * columns) {
            positionViewAtBeginning()
        }
    }
    Keys.onPressed: function (event) {
        if (shown === "null" || event.modifiers & Qt.ControlModifier) {
            return
        }
        event.accepted = true
        switch (event.key) {
        case Qt.Key_Left:
            step(along(-1))
            break
        case Qt.Key_Right:
            step(along(1))
            break
        case Qt.Key_Up:
            step(across(-1))
            break
        case Qt.Key_Down:
            step(across(1))
            break
        default:
            event.accepted = false
        }
    }

    HoverHandler {
        id: pointer
        parent: tab
        onHoveredChanged: tab.follow()
    }

    // The headings lie over their rows of gaps. One that may no longer hold, while the list
    // waits for the pointer to leave, is not shown.
    component Heading: KanteSectionLabel {
        required property string group
        readonly property int cell: tab.model ? tab.model.findIndex(function (one) { return one.heading === group }) : -1
        parent: tab.contentItem
        visible: cell >= 0 && tab.shown === tab.staying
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
        text: tab.stationStands ? Lang.t("Behält den Sender", "Keeps the station")
            : Lang.t("Sender läuft weiter", "The station plays on")
    }
    Heading {
        objectName: "stationInterrupted"
        group: "stops"
        text: Lang.t("Unterbricht den Sender", "Interrupts the station")
    }

    readonly property real margin: KanteStyle.unit(20)
    readonly property real gap: KanteStyle.unit(20)
    // As many as fit, but not others under the palette: that makes the rows anew.
    readonly property int fit: Math.max(1, Math.floor((width - 2 * margin) / KanteStyle.unit(220)))
    property int columns: 1
    onFitChanged: arrange()
    function arrange() {
        if (!covered) {
            columns = fit
        }
    }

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
            }
        }
    }
}
