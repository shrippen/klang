import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "commands.js" as Commands
import "comingqueue.js" as Coming
import "radio.js" as Radio

// The internet radios the server keeps. A tap or Enter tunes in; on the one that is on it
// pauses or goes on.
//
//   INTERNET RADIO
//   ▣  Name
//   ▣  Name            <- on: marked, with its title and state
//      Title · Buffering …
Item {
    id: radios

    /** The KlangApp object. */
    property var app
    /** The id of a `tuneLive` asked elsewhere (the command palette): its failure shows here. */
    property int asked: 0

    readonly property var told: app ? JSON.parse(app.radios) : []
    // What is listed: `told`, or ahead of it the person's last move. Only another list
    // makes the rows anew, which takes the keys off them.
    property var stations: []
    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var air: status.onAir || null
    readonly property string airId: air ? air.id : ""
    // A list changes rarely: asked anew only after this long.
    readonly property int staleMs: 300000
    property real askedAt: 0

    // Its height with every row out: the tab around it then scrolls, not the list.
    readonly property real natural: heading.height + 2 * sizes.margin
        + (failure.visible ? failure.height + sizes.margin : 0)
        + (stations.length > 0 ? list.contentHeight : sizes.hint)

    function ask() {
        askedAt = Date.now()
        load.request = app.loadRadios()
    }
    // Onto the first row; false while there is none.
    function enter() {
        var first = list.itemAtIndex(0)
        if (first) {
            first.forceActiveFocus()
        }
        return first !== null
    }
    function press(id) {
        if (air && air.id === id) {
            // Also a new wish: what failed before is over.
            tuning.request = 0
            Commands.playPause(app, Coming.running(status))
            return
        }
        tuning.request = app.tuneLive(id)
    }
    // Under the name of the one on: what runs, and how it is.
    function about(id) {
        if (!air || air.id !== id) {
            return ""
        }
        return [air.title, Radio.state(air, Lang.de) || "Live"].filter(Boolean).join(" · ")
    }

    function take(list) {
        if (JSON.stringify(list) !== JSON.stringify(stations)) {
            stations = list
        }
    }
    // The row `from` to `to`, kept by the service; the keys go with it.
    function move(from, to) {
        var next = Radio.moved(stations, from, to)
        var scrolled = list.contentY
        take(next)
        app.orderRadios(JSON.stringify(next.map(function (station) { return station.id })))
        // The command palette lists them from `app.radios`.
        ask()
        list.forceLayout()
        list.contentY = scrolled
        var row = list.itemAtIndex(Math.max(0, Math.min(next.length - 1, to)))
        if (row) {
            row.grip.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    onToldChanged: take(told)
    onAskedChanged: tuning.request = asked
    // Over once another station gets going.
    onAirIdChanged: {
        if (airId !== "" && !tuning.running) {
            tuning.request = 0
        }
    }
    Component.onCompleted: {
        take(told)
        tuning.request = asked
        ask()
    }
    onVisibleChanged: {
        if (visible && Date.now() - askedAt > staleMs) {
            ask()
        }
    }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(8)
        readonly property real cover: KanteStyle.unit(40)
        // Room for the hint where there is no station.
        readonly property real hint: KanteStyle.unit(130)
        // Every row asks for the same size: one file each.
        readonly property int coverPixels: 96
    }

    // The station being tuned: the line under the heading says that it is, or why not.
    LoadState {
        id: tuning
        app: radios.app
        display: false
        onFinished: {
            // Another choice took its place: nothing went wrong.
            if (tuning.replaced) {
                tuning.request = 0
            }
        }
    }

    KanteSectionLabel {
        id: heading
        anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: sizes.margin * 2; rightMargin: sizes.margin * 2 }
        text: Lang.t("Internetradio", "Internet radio")
    }
    QQC2.Label {
        id: failure
        objectName: "radioFailure"
        anchors { left: heading.left; right: heading.right; top: heading.bottom; topMargin: sizes.margin }
        visible: tuning.phase === "failed" || tuning.phase === "loading"
        text: tuning.phase === "loading" ? Lang.t("Sender wird geladen …", "Tuning …")
            : Lang.t("Sender nicht gestartet: %1", "The station did not start: %1").arg(Radio.loadReason(tuning.reason, Lang.de))
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: tuning.phase === "failed" ? KanteStyle.negativeTextColor : KanteStyle.mutedTextColor
    }
    Item {
        anchors { left: parent.left; right: parent.right; top: failure.visible ? failure.bottom : heading.bottom; bottom: parent.bottom; topMargin: sizes.margin }

        LoadState {
            id: load
            objectName: "radioLoad"
            app: radios.app
            display: radios.stations.length === 0
            emptyTitle: Lang.t("Keine Internetradios", "No internet radios")
            emptyText: Lang.t("Sender legst du in Navidrome unter „Radios“ an.", "Add stations in Navidrome under “Radios”.")
            // An order that was not written: the list is as before, `told` did not change.
            onFinished: function (kind, outcome) {
                if (outcome === "ok") {
                    radios.take(radios.told)
                }
            }
        }
        ListView {
            id: list
            objectName: "radios"
            anchors { fill: parent; leftMargin: sizes.margin; rightMargin: sizes.margin }
            clip: true
            model: radios.stations
            QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
            // Only where the list scrolls itself: under the dial every row is out, and the
            // wheel is the tab's.
            Wheel { target: list.contentHeight > list.height + 1 ? list : null }

            delegate: KanteListRow {
                id: row
                required property var modelData
                required property int index

                objectName: "radio"
                width: list.width
                text: modelData.name
                subtitle: radios.about(modelData.id)
                selected: !!radios.air && radios.air.id === modelData.id
                density: KanteListRow.Density.Comfortable
                onClicked: radios.press(modelData.id)
                // Tab walks the whole list, past what is on screen.
                onActiveFocusChanged: {
                    if (activeFocus) {
                        list.positionViewAtIndex(index, ListView.Contain)
                    }
                }
                Accessible.onPressAction: radios.press(modelData.id)

                Cover {
                    width: sizes.cover
                    height: sizes.cover
                    app: radios.app
                    art: row.modelData.cover
                    note: Radio.ICON
                    pixels: sizes.coverPixels
                }

                readonly property Item grip: handle
                // A dragged row follows the pointer, over the others.
                z: handle.offset !== 0 ? 1 : 0
                transform: Translate { y: handle.offset }
                trailing: SortGrip {
                    id: handle
                    visible: radios.stations.length > 1
                    index: row.index
                    count: radios.stations.length
                    name: row.modelData.name
                    step: row.height
                    onMoved: function (to) { Qt.callLater(radios.move, row.index, to) }
                }
            }
        }
    }
}
