import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "running.js" as Running
import "lang.js" as Lang

// The running waveform: the head stands, the song runs under it, its bar lines with it. As the
// next song's mix comes near, it lies on a second lane below, its bars under the song's.
//
//              jetzt
//    ▁▃█▅▂▁▃█▅▂▁│▃█▅▂▁▃█▅▂▁▃█     the song
//    |    |    |│   |    |
//    |    |    |│▂▃█▅▂▁▃█    the next one, from the mix on
//    −4 s      0 s     +4 s    +8 s
//
// Alone a song has the whole height; the next one coming into sight, it glides into the
// upper half. Without a song, as on a station, only a flat line stands there.
//
// The wheel (or + and −) changes how much is seen, dragging moves the song and jumps on
// release, the arrow keys jump a bar. The position glides between the player's reports.
LiveDisplay {
    id: display

    readonly property var status: {
        if (!app || posed) {
            return ({})
        }
        return JSON.parse(app.status)
    }
    readonly property var made: posed ? Running.posed() : null

    /** Seconds of the axis across the whole width, 4 to 30. */
    property real span: Running.SPAN_S
    // Seconds before and after the head; of the span alone, so a width still being laid
    // out never makes a mix look near.
    readonly property real back: span * Running.HEAD
    readonly property real ahead: span - back
    readonly property real head: plot.width * Running.HEAD
    readonly property real pixels: plot.width / span

    // What there is to show: the songs on the axis and the axis at the song's second.
    readonly property var scene: posed
        ? { lanes: [{ id: "posed", title: "", points: [[0, 0]], begins: 0, ends: 24 }], lead: null, now: 8 }
        : status.song && !status.onAir
            ? Running.scene(status, back, ahead)
            : { lanes: [], lead: null, now: 0 }
    readonly property var lead: scene.lead
    /** No song to run: no head, no axis, nothing to take hold of. */
    readonly property bool bare: !posed && lead === null
    /** Milliseconds a lane takes to give or take room; 0 is at once. */
    readonly property int glide: !KanteStyle.motion ? 0
        : KanteStyle.active ? KanteStyle.duration : Kirigami.Units.longDuration
    readonly property real tempo: (status.tempo || 100) / 100

    // The axis shown: it glides after `target`, which is where the player last said.
    readonly property real target: scene.now
    property real shown: 0
    // Seconds since the last report.
    property real since: 0
    // After a jump: the second of the song it went to, running on until the reports are
    // there, and the reports before that which are not followed.
    property real aim: 0
    // As Seek.qml: the status is told ten times a second.
    Timer {
        id: settle
        interval: 300
        onTriggered: {
            display.since = 0
            display.follow()
        }
    }
    /** The list it stands in, if any, and that list's `Wheel`: see NotchWheel. */
    property Flickable within: null
    property var pager: null
    /** Pixels the hand has moved the song. */
    property real drag: 0
    readonly property real at: shown - drag / pixels

    // Per song id what its lane is made of; changed only when that changes, so the drawing
    // is not built anew with every report.
    property var shapes: ({})
    /** The ids of the songs shown; set only as they change, so nothing is asked anew. */
    property var wanted: []
    readonly property string leadId: lead ? lead.id : ""
    readonly property var leadBars: leadId && songs.bars[leadId] ? songs.bars[leadId] : []
    readonly property real leadSecond: lead ? Math.max(0, Running.secondOf(lead, at)) : 0
    readonly property bool playable: lead !== null && !!app

    implicitHeight: KanteStyle.unit(128)
    activeFocusOnTab: !bare
    Accessible.role: Accessible.Slider
    Accessible.name: names.running
    Accessible.description: description()
    Accessible.onIncreaseAction: jump(1)
    Accessible.onDecreaseAction: jump(-1)
    DisplayNames { id: names }

    function description() {
        if (!playable) {
            return Lang.t("Keine Wellenform", "No waveform")
        }
        if (songs.failed[leadId] !== undefined) {
            return Lang.t("Keine Wellenform: %1", "No waveform: %1").arg(songs.failed[leadId])
        }
        if (songs.waves[leadId] === undefined) {
            return Lang.t("Wellenform lädt", "Loading the waveform")
        }
        return Lang.t("%1, Ausschnitt %2 s", "%1, %2 s in view")
            .arg(Running.clock(leadSecond)).arg(Math.round(span))
    }

    RunningData {
        id: songs
        app: display.posed ? null : display.app
        wanted: display.wanted
        asking: display.seen
    }

    function jumpTo(second) {
        if (!playable) {
            return
        }
        var length = status.length || status.song.duration || 0
        var to = length > 0 ? Math.min(second, length - 0.5) : second
        to = Math.max(0, to)
        app.seek(to)
        aim = to
        settle.restart()
        shown = Running.axisOf(lead, to)
    }

    function jump(direction) {
        jumpTo(Running.barStep(leadBars, leadSecond, direction))
    }

    function zoom(direction) {
        span = Running.zoomed(span, direction)
    }

    Keys.onLeftPressed: jump(-1)
    Keys.onRightPressed: jump(1)
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Plus || event.key === Qt.Key_Equal) {
            zoom(1)
            event.accepted = true
        } else if (event.key === Qt.Key_Minus) {
            zoom(-1)
            event.accepted = true
        }
    }

    // Without motion, or far off (a jump, another song), it is there at once.
    function follow() {
        if (!settle.running && (!KanteStyle.motion || !live || Math.abs(target - shown) > 0.5)) {
            shown = target
        }
    }
    onTargetChanged: {
        since = 0
        follow()
    }
    onLeadIdChanged: {
        if (settle.running) {
            settle.stop()
            follow()
        }
    }
    onLiveChanged: {
        if (!live) {
            shown = target
        }
    }
    Component.onCompleted: {
        shown = target
        sync()
    }

    onStep: function (seconds, sound) {
        if (sound !== LiveDisplay.Step.Playing) {
            return
        }
        if (!KanteStyle.motion) {
            return
        }
        since = Math.min(0.5, since + seconds)
        aim += seconds * tempo
        var next = shown + seconds * tempo
        if (!settle.running) {
            next += (target + since * tempo - next) * Math.min(1, seconds * 5)
        }
        shown = next
    }

    // Keeps the model of the lanes to the songs of the scene: a song keeps its item, so it
    // can move up when the one above has left.
    function sync() {
        var lanes = scene.lanes
        for (var i = rows.count - 1; i >= 0; i--) {
            var id = rows.get(i).song
            if (!lanes.some(function (lane, row) { return key(lanes, row) === id })) {
                rows.remove(i)
            }
        }
        var next = {}
        lanes.forEach(function (lane, row) {
            var name = key(lanes, row)
            var made = JSON.stringify([lane.points, lane.begins, lane.ends])
            next[name] = shapes[name] && shapes[name].made === made ? shapes[name]
                : { made: made, id: lane.id, title: lane.title, points: lane.points,
                    begins: lane.begins, ends: lane.ends }
        })
        shapes = next
        var ids = []
        lanes.forEach(function (lane) {
            if (!posed && ids.indexOf(lane.id) < 0) {
                ids.push(lane.id)
            }
        })
        if (ids.join("\n") !== wanted.join("\n")) {
            wanted = ids
        }
        lanes.forEach(function (lane, row) {
            var name = key(lanes, row)
            for (var i = 0; i < rows.count; i++) {
                if (rows.get(i).song === name) {
                    rows.setProperty(i, "place", row)
                    return
                }
            }
            rows.append({ song: name, place: row })
        })
    }
    // A song mixed into itself (repeat) has two lanes.
    function key(lanes, row) {
        return row > 0 && lanes[0].id === lanes[row].id ? lanes[row].id + "+" : lanes[row].id
    }
    onSceneChanged: {
        sync()
        // The axis may be another one now: the second aimed at is where it was.
        if (settle.running && lead) {
            shown = Running.axisOf(lead, aim)
        }
    }

    ListModel { id: rows }

    Item {
        id: plot
        objectName: "plot"
        width: parent.width
        height: parent.height - legend.height - display.foot
        readonly property real row: height / 2
        // A lane glides in from where there is none yet.
        clip: true

        Repeater {
            model: rows
            RunningLane {
                id: laneItem
                required property string song
                required property int place
                readonly property var mine: display.shapes[song] || null
                readonly property string songOf: mine ? mine.id : ""

                objectName: place === 0 ? "upperLane" : "lowerLane"
                // 0 alone, 1 in its half; and 0 above, 1 below. Both glide as the other
                // song comes and goes: the drawing is only scaled, not built anew.
                property real split: rows.count > 1 ? 1 : 0
                property real low: place > 0 ? 1 : 0
                property bool placed: false
                Component.onCompleted: placed = true
                Behavior on split {
                    NumberAnimation { duration: display.glide; easing.type: Easing.InOutQuad }
                }
                Behavior on low {
                    NumberAnimation { duration: display.glide; easing.type: Easing.InOutQuad }
                }
                // The lower one comes up from nothing over the one giving way.
                opacity: placed || place === 0 ? 1 : 0
                Behavior on opacity {
                    NumberAnimation { duration: display.glide }
                }
                width: plot.width
                y: low * plot.row
                height: plot.height - split * (plot.height - plot.row)
                // The names on the outside, so the bar lines of both songs meet.
                nameRoom: split * KanteStyle.unit(14)
                nameEdge: place > 0 ? RunningLane.Edge.Below : RunningLane.Edge.Above
                shape: mine
                wave: display.posed ? display.made.wave : (songs.waves[songOf] || null)
                bars: display.posed ? display.made.bars : (songs.bars[songOf] || [])
                now: display.at
                pixels: display.pixels
                head: display.head

                // Which song this is, as soon as there are two.
                name: {
                    if (rows.count < 2 || !mine) {
                        return ""
                    }
                    return place > 0 && display.leadId !== songOf
                        ? Lang.t("Danach: %1", "Next: %1").arg(mine.title) : mine.title
                }
            }
        }

        // A flat line stands where nothing is drawn yet.
        Rectangle {
            objectName: "flat"
            visible: !display.posed && (!display.lead || !songs.waves[display.leadId])
            y: plot.height / 2
            width: parent.width
            height: KanteStyle.borderWidth
            color: KanteStyle.mutedTextColor
            opacity: KanteStyle.dimOpacity
        }

        Rectangle {
            objectName: "head"
            visible: !display.bare
            x: Math.round(display.head)
            width: KanteStyle.lineWidth
            height: parent.height
            color: KanteStyle.textColor
        }

        HoverHandler { id: hover }
        KanteHoverTip {
            // What lies under the pointer.
            readonly property bool lower: hover.point.position.y > plot.row
            readonly property var lane: lower && display.scene.lanes.length > 1
                ? display.scene.lanes[1] : display.scene.lanes[0] || null
            readonly property real second: lane
                ? Running.secondOf(lane, display.at + (hover.point.position.x - display.head) / display.pixels) : 0
            readonly property var lines: lane && songs.bars[lane.id] ? songs.bars[lane.id] : []
            text: {
                if (!lane || second < lane.begins || second > lane.ends) {
                    return ""
                }
                var parts = [lane.title, Running.clock(second)]
                var bar = Running.barAt(lines, second)
                if (bar > 0 && second < songs.numbered[lane.id]) {
                    parts.push(Lang.t("Takt %1", "Bar %1").arg(bar))
                }
                return parts.filter(function (part) { return part !== "" }).join(" · ")
            }
        }

        MouseArea {
            id: area
            objectName: "scrub"
            anchors.fill: parent
            enabled: !display.bare
            preventStealing: true
            property real pressedAt: 0
            property bool moving: false
            onPressed: function (mouse) {
                display.forceActiveFocus(Qt.MouseFocusReason)
                pressedAt = mouse.x
                moving = false
            }
            onPositionChanged: function (mouse) {
                if (display.playable && (moving || Math.abs(mouse.x - pressedAt) > Application.styleHints.startDragDistance)) {
                    moving = true
                    display.drag = mouse.x - pressedAt
                }
            }
            onReleased: {
                if (moving) {
                    var axis = display.at
                    display.drag = 0
                    display.jumpTo(Running.secondOf(display.lead, axis))
                }
                moving = false
            }
            onCanceled: {
                display.drag = 0
                moving = false
            }
        }

        NotchWheel {
            anchors.fill: parent
            enabled: !display.bare
            within: display.within
            pager: display.pager
            onNotched: function (notches) {
                for (var i = 0; i < Math.abs(notches); i++) {
                    display.zoom(notches > 0 ? 1 : -1)
                }
            }
        }
    }

    // The time axis: seconds from the head.
    // Half a mark more than the widest: the one at an edge is pushed inwards.
    TextMetrics {
        id: widest
        font: KanteStyle.labelFont()
        text: "−00 s"
        readonly property real room: advanceWidth * 1.6
    }
    Repeater {
        model: {
            if (display.bare) {
                return []
            }
            var step = Running.markStep(display.span, display.pixels, widest.room)
            var out = []
            for (var s = -Math.floor(display.back / step) * step; s <= display.ahead; s += step) {
                out.push(s)
            }
            return out
        }
        DisplayMark {
            required property real modelData
            text: (modelData > 0 ? "+" : modelData < 0 ? "−" : "") + Math.abs(modelData) + " s"
            x: Math.max(0, Math.min(display.width - width,
                display.head + modelData * display.pixels - width / 2))
            y: plot.height
        }
    }

    Row {
        id: legend
        visible: !display.bare
        anchors.bottom: parent.bottom
        spacing: KanteStyle.unit(10)
        Repeater {
            model: [
                { name: Lang.t("Tief", "Low"), color: KanteStyle.accentColor },
                { name: Lang.t("Mittel", "Mid"), color: KanteStyle.infoColor },
                { name: Lang.t("Hoch", "High"), color: KanteStyle.textColor }
            ]
            Row {
                required property var modelData
                spacing: KanteStyle.unit(4)
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: KanteStyle.unit(8)
                    height: width
                    color: modelData.color
                }
                DisplayMark { text: modelData.name }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: display.activeFocus
        color: "transparent"
        border.width: KanteStyle.lineWidth
        border.color: KanteStyle.focusColor
    }
}
