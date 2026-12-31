import QtQuick
import QtQuick.Shapes
import Kante
import "eq.js" as Eq
import "lang.js" as Lang

// The EQ's frequency response: hertz across (logarithmic), dB up, each band a handle to drag
// or to move with the keys. Holds nothing: it shows `bands` and asks for changes.
//
//   +12 ┤        ▢
//     0 ┤───▢──╱──╲────▢──
//   -12 ┤
//       20   100   1k   10k
Item {
    id: graph

    property var bands: []
    /** The gain at each of `frequencies`, in dB. */
    property var curve: []
    property var frequencies: []
    property int selected: 0
    /** The EQ is off: the curve is drawn faint. */
    property bool dimmed: false
    /** A handle is held by the pointer. */
    property bool dragging: false
    /** What was held or repeating moves nothing until pressed anew: see `stop`. */
    property bool stopped: false

    signal picked(int index)
    /** A band with new values, `at` its index. */
    signal moved(int at, var band)
    signal removed(int at)
    /** The pointer let go. */
    signal released()

    readonly property real handle: KanteStyle.unit(16)
    readonly property real padLeft: KanteStyle.unit(44)
    readonly property real padBottom: KanteStyle.unit(40)
    readonly property real plotW: Math.max(1, width - padLeft - handle)
    readonly property real plotH: Math.max(1, height - padBottom - handle)

    function xOf(hz) { return padLeft + Eq.across(hz) * plotW }
    function yOf(db) { return handle / 2 + (Eq.MAX_DB - Eq.clamp(db, -Eq.MAX_DB, Eq.MAX_DB)) / (2 * Eq.MAX_DB) * plotH }
    function hzOf(x) { return Eq.hzAt((x - padLeft) / plotW) }
    function dbOf(y) { return Eq.MAX_DB - (y - handle / 2) / plotH * 2 * Eq.MAX_DB }
    /** The handle of band `index`, for the focus. */
    function handleAt(index) { return handles.itemAt(index) }

    function axisText(hz) { return hz >= 1000 ? hz / 1000 + "k" : String(hz) }

    /** `band` after a key; null if the key is none of the graph's. */
    function keyed(band, event) {
        var next = Eq.tidy(band)
        var leap = event.modifiers & Qt.ShiftModifier ? Eq.HZ_LEAP : Eq.HZ_STEP
        var rise = Eq.hasGain(band.kind) ? Eq.DB_STEP : 0
        switch (event.key) {
        case Qt.Key_Left: next.hz = band.hz / leap; break
        case Qt.Key_Right: next.hz = band.hz * leap; break
        case Qt.Key_Up: next["gain-db"] = band["gain-db"] + rise; break
        case Qt.Key_Down: next["gain-db"] = band["gain-db"] - rise; break
        case Qt.Key_Plus: next.q = band.q * Eq.Q_STEP; break
        case Qt.Key_Minus: next.q = band.q / Eq.Q_STEP; break
        default: return null
        }
        return Eq.tidy(next)
    }

    /** The bands became others: the drag and a held key end here. */
    function stop() {
        stopped = true
        dragging = false
    }

    /** A key pressed on the handle of band `index`; true if it was one of the graph's. */
    function key(index, event) {
        if (stopped && event.isAutoRepeat) {
            return true
        }
        stopped = false
        if (event.key === Qt.Key_Delete) {
            graph.removed(index)
            return true
        }
        var next = graph.keyed(graph.bands[index], event)
        if (next) {
            graph.moved(index, next)
        }
        return !!next
    }

    implicitHeight: KanteStyle.unit(240)

    Rectangle {
        x: graph.padLeft
        y: graph.handle / 2
        width: graph.plotW
        height: graph.plotH
        color: KanteStyle.sunkenColor
        border.width: 1
        border.color: KanteStyle.frameColor
    }
    Repeater {
        model: Eq.DB_MARKS
        delegate: Item {
            required property real modelData
            Rectangle {
                x: graph.padLeft
                y: graph.yOf(modelData)
                width: graph.plotW
                height: 1
                color: modelData === 0 ? KanteStyle.frameColor : KanteStyle.ruleColor
            }
            Text {
                textFormat: Text.PlainText
                x: graph.padLeft - width - KanteStyle.unit(6)
                y: graph.yOf(modelData) - height / 2
                text: (modelData > 0 ? "+" : "") + modelData
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.labelFont().pointSize, false)
            }
        }
    }
    Repeater {
        model: Eq.HZ_MARKS
        delegate: Item {
            required property real modelData
            Rectangle {
                x: graph.xOf(modelData)
                y: graph.handle / 2
                width: 1
                height: graph.plotH
                color: KanteStyle.ruleColor
            }
            Text {
                textFormat: Text.PlainText
                x: Math.min(graph.width - width, graph.xOf(modelData) - width / 2)
                y: graph.handle / 2 + graph.plotH + KanteStyle.unit(6)
                text: graph.axisText(modelData)
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.labelFont().pointSize, false)
            }
        }
    }
    Text {
        textFormat: Text.PlainText
        objectName: "hzTitle"
        x: graph.padLeft + (graph.plotW - width) / 2
        y: graph.height - height
        text: Lang.t("Frequenz (Hz)", "Frequency (Hz)")
        color: KanteStyle.mutedTextColor
        font: KanteStyle.smallFont
    }
    Text {
        textFormat: Text.PlainText
        objectName: "dbTitle"
        x: -width / 2 + height / 2
        y: graph.handle / 2 + (graph.plotH - height) / 2
        rotation: -90
        text: Lang.t("Verstärkung (dB)", "Gain (dB)")
        color: KanteStyle.mutedTextColor
        font: KanteStyle.smallFont
    }

    Shape {
        anchors.fill: parent
        antialiasing: true
        opacity: graph.dimmed ? 0.4 : 1
        ShapePath {
            strokeColor: KanteStyle.dataColor(0)
            strokeWidth: 2
            fillColor: "transparent"
            joinStyle: ShapePath.MiterJoin
            PathPolyline {
                path: graph.curve.map(function (db, i) { return Qt.point(graph.xOf(graph.frequencies[i]), graph.yOf(db)) })
            }
        }
    }

    Repeater {
        id: handles
        model: graph.bands.length
        delegate: Rectangle {
            id: dot
            required property int index
            readonly property var band: graph.bands[index] || ({ kind: "peak", hz: Eq.MIN_HZ, "gain-db": 0, q: 1 })
            readonly property bool chosen: graph.selected === index
            readonly property string words: Lang.t("Band ", "Band ") + (index + 1) + ": " + Eq.said(band, Lang.de)

            objectName: "handle" + index
            width: graph.handle
            height: graph.handle
            x: graph.xOf(band.hz) - width / 2
            y: graph.yOf(Eq.hasGain(band.kind) ? band["gain-db"] : 0) - height / 2
            z: chosen ? 2 : 1
            color: chosen ? KanteStyle.focusColor : KanteStyle.cardColor
            border.width: activeFocus ? 3 : 2
            border.color: chosen ? KanteStyle.strongTextColor : KanteStyle.textColor

            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            Accessible.name: words
            Accessible.description: words
            onActiveFocusChanged: if (activeFocus) graph.picked(index)

            Keys.onPressed: function (event) { event.accepted = graph.key(dot.index, event) }

            KanteHoverTip { text: dot.words }

            MouseArea {
                anchors.fill: parent
                // A finger takes more than the square.
                anchors.margins: -KanteStyle.unit(6)
                preventStealing: true
                onPressed: {
                    graph.stopped = false
                    dot.forceActiveFocus()
                    graph.picked(dot.index)
                }
                onPositionChanged: function (mouse) {
                    if (graph.stopped) {
                        return
                    }
                    var at = mapToItem(graph, mouse.x, mouse.y)
                    var next = Eq.tidy(dot.band)
                    next.hz = graph.hzOf(at.x)
                    if (Eq.hasGain(next.kind)) {
                        next["gain-db"] = graph.dbOf(at.y)
                    }
                    graph.dragging = true
                    graph.moved(dot.index, Eq.tidy(next))
                }
                onReleased: {
                    graph.dragging = false
                    graph.released()
                }
                onCanceled: {
                    graph.dragging = false
                    graph.released()
                }
            }
        }
    }
}
