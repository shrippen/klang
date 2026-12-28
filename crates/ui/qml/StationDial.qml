import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "stations.js" as Stations

// A knob with a pointer inside a ring of detents, one per station, open below; straight down
// is "off". Turned by dragging round, the wheel, the arrows or a tap; it tunes once it has
// rested.
//
//           90 00
//        80   ╭───╮   10
//  Lang her  │  ▲  │   ruhig
//        Neu  ╰───╯  wach
//           ♥    ▼ off
Item {
    id: dial

    /** The stations, `Stations.sorted`. */
    property var stations: []
    /** The place turned to; -1 is off. */
    property int chosen: -1
    /** The place pointed at; -1 for none. */
    property int hovered: -1
    /** The person turned, and it has not tuned yet. */
    readonly property bool turning: rest.running

    /** The dial rested on a station. */
    signal tune(int index)
    /** Enter or Space on a station. */
    signal pressed(int index)

    readonly property int restMs: 400
    readonly property int notch: 120
    readonly property var places: Stations.angles(stations)
    readonly property real ring: width / 2 - KanteStyle.unit(56)
    readonly property real knob: ring - KanteStyle.unit(20)
    readonly property real mark: KanteStyle.unit(8)
    // Made before the names are laid out: made within that, it would count as a change.
    readonly property font wordFont: KanteStyle.labelFont()
    readonly property real wordHeight: words.height
    readonly property var labels: Stations.labels(
        { side: width, label: ring + KanteStyle.unit(10), knob: knob, height: wordHeight,
          measure: function (text) { return words.advanceWidth(KanteStyle.caps(text, wordFont)) } },
        stations, places, [chosen, hovered], Lang.de)
    readonly property bool moves: KanteStyle.motion && Kirigami.Units.longDuration > 0

    // The way to "off" goes by the side the pointer is on.
    property real offAngle: 180
    onChosenChanged: {
        if (chosen >= 0 && chosen < places.length) {
            offAngle = places[chosen] < 0 ? -180 : 180
        }
    }

    implicitHeight: width
    activeFocusOnTab: true
    Accessible.role: Accessible.Dial
    Accessible.name: chosen >= 0 && stations[chosen]
        ? Lang.t("Sender: %1", "Station: %1").arg(Lang.t(stations[chosen].de, stations[chosen].en))
        : Lang.t("Sender: aus", "Station: off")
    Accessible.focusable: true
    Accessible.onIncreaseAction: step(1)
    Accessible.onDecreaseAction: step(-1)
    Accessible.onPressAction: confirm()

    function detent(index) { return Stations.point(width / 2, height / 2, ring, places[index]) }

    // Turned by the person: it tunes once it stands.
    function turnTo(index) {
        if (index < 0 || index >= stations.length || index === chosen) {
            return
        }
        chosen = index
        rest.restart()
    }
    // From off, forwards is the first and backwards the last.
    function step(by) {
        var from = chosen >= 0 ? chosen : (by > 0 ? -1 : stations.length)
        turnTo(Math.max(0, Math.min(stations.length - 1, from + by)))
    }
    function confirm() {
        if (chosen < 0) {
            return
        }
        rest.stop()
        pressed(chosen)
    }
    /** The dial goes to `index` by itself, without tuning. */
    function show(index) {
        rest.stop()
        chosen = index
    }

    Timer {
        id: rest
        interval: dial.restMs
        onTriggered: dial.tune(dial.chosen)
    }

    // Space is the player's key for play and pause; here it is the dial's.
    Keys.onShortcutOverride: function (event) {
        event.accepted = event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier
    }
    Keys.onPressed: function (event) {
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier)) {
            return
        }
        event.accepted = true
        switch (event.key) {
        case Qt.Key_Right:
        case Qt.Key_Up:
            step(1)
            break
        case Qt.Key_Left:
        case Qt.Key_Down:
            step(-1)
            break
        case Qt.Key_Home:
            turnTo(0)
            break
        case Qt.Key_End:
            turnTo(stations.length - 1)
            break
        case Qt.Key_Space:
        case Qt.Key_Return:
        case Qt.Key_Enter:
            if (!event.isAutoRepeat) {
                confirm()
            }
            break
        default:
            event.accepted = false
        }
    }

    /** The wheel turns the dial; off where the page scrolls: the dial would come under the
     *  pointer and tune. */
    property bool wheels: true
    // One notch, one detent; a touchpad's small turns add up.
    property real turned: 0
    WheelHandler {
        enabled: dial.wheels
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: function (event) {
            dial.turned += event.angleDelta.y
            var notches = Math.trunc(dial.turned / dial.notch)
            if (notches !== 0) {
                dial.turned -= notches * dial.notch
                dial.step(notches)
            }
        }
    }

    function labelAt(x, y) {
        for (var i = 0; i < labels.length; i++) {
            var l = labels[i]
            if (l.shown && x >= l.x && x <= l.x + l.width && y >= l.y && y <= l.y + l.height) {
                return i
            }
        }
        return -1
    }
    function under(x, y) {
        var named = labelAt(x, y)
        var from = Math.hypot(x - width / 2, y - height / 2)
        return named >= 0 ? named : from > knob ? Stations.nearest(places, Stations.angleOf(x - width / 2, y - height / 2)) : -1
    }

    MouseArea {
        property point from
        property bool drags: false
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        cursorShape: dial.hovered >= 0 ? Qt.PointingHandCursor : Qt.ArrowCursor
        onPressed: function (event) {
            dial.forceActiveFocus(Qt.MouseFocusReason)
            from = Qt.point(event.x, event.y)
            drags = false
            dial.turnTo(dial.under(event.x, event.y))
        }
        // Held, the pointer follows round, also over the knob; a slip of a click is no turn.
        onPositionChanged: function (event) {
            if (pressed) {
                drags = drags || Math.hypot(event.x - from.x, event.y - from.y) >= Application.styleHints.startDragDistance
                if (!drags) {
                    return
                }
                dial.turnTo(Stations.nearest(dial.places, Stations.angleOf(event.x - width / 2, event.y - height / 2)))
                return
            }
            dial.hovered = dial.under(event.x, event.y)
        }
        onExited: dial.hovered = -1
    }

    FontMetrics {
        id: words
        font: dial.wordFont
    }

    // The knob and its pointer.
    Rectangle {
        anchors.centerIn: parent
        width: 2 * dial.knob
        height: width
        radius: width / 2
        color: KanteStyle.sunkenColor
        border.width: dial.activeFocus ? 2 : 1
        border.color: dial.activeFocus ? KanteStyle.accentColor : KanteStyle.frameColor
    }
    Item {
        objectName: "pointer"
        anchors.centerIn: parent
        width: 2 * dial.knob
        height: width
        rotation: dial.chosen >= 0 && dial.chosen < dial.places.length ? dial.places[dial.chosen] : dial.offAngle
        Behavior on rotation {
            enabled: dial.moves
            SpringAnimation { spring: 4; damping: 0.4; epsilon: 0.2 }
        }
        KantePolygon {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: KanteStyle.unit(4) }
            width: KanteStyle.unit(6)
            height: KanteStyle.unit(20)
            cutTopRight: KanteStyle.unit(3)
            fillColor: dial.chosen >= 0 ? KanteStyle.accentColor : KanteStyle.mutedTextColor
        }
    }

    Repeater {
        model: dial.stations.length
        KantePolygon {
            required property int index
            readonly property var at: dial.detent(index)
            x: at.x - width / 2
            y: at.y - height / 2
            width: dial.mark
            height: width
            cutTopRight: width / 3
            fillColor: index === dial.chosen ? KanteStyle.accentColor
                : index === dial.hovered ? KanteStyle.textColor : KanteStyle.frameColor
        }
    }
    Repeater {
        model: dial.labels.length
        Text {
            required property int index
            readonly property var label: dial.labels[index]
            visible: !!label && label.shown
            x: label ? label.x : 0
            y: label ? label.y : 0
            text: label ? KanteStyle.caps(label.text, font) : ""
            textFormat: Text.PlainText
            font: words.font
            color: index === dial.chosen ? KanteStyle.accentTextColor : KanteStyle.textColor
            Accessible.ignored: true
        }
    }
}
