import QtQuick
import Kante
import "visual.js" as Sound
import "lang.js" as Lang

// Bar clock: all bars of the song as a ring, clockwise from 12, each as long as it is loud,
// in groups of 4 and 16. The bar now is a wedge that fills beat by beat; a hand goes round
// once a minute. Without a grid the ring counts seconds and the middle tells the time.
//
//         ╷╷╷╷ ╷╷╷╷
//      ▮▮▮  ▲    ╷╷╷     ▮ played   ╷ to come
//      ▮▮  Bar 57  ╷╷
//       ▮▮▮  154  ▟▌◀ now, 3 of 4 beats
VisualDisplay {
    id: clock

    // The song and where it is, in seconds.
    property string songId: ""
    property real position: 0
    property real length: 0
    /** Loads the song's grid while shown; false in a preview, which only shows one. */
    property bool asks: true

    readonly property var shape: app ? JSON.parse(app.grid) : ({ id: "", bpm: 0, bars: [], loudness: [] })
    readonly property bool gridded: songId !== "" && shape.id === songId && shape.bars.length > 1

    /** The time drawn: it runs on between the player's reports. */
    property real at: position
    // How far it was ahead at the last report, less what it gave back since.
    property real ahead: 0
    readonly property int bar: gridded ? barAt(at) : 0
    /** The beat of the bar, 1 to 4; 0 before the first bar. */
    readonly property int beatOfBar: gridded ? beatAt(at, bar) : 0
    /** How far the bass pushes the middle. */
    readonly property real pulse: calm ? 0 : low
    /** How much of the ring has run in, 0..1. */
    property real grown: 0

    Accessible.name: names.clock
    Accessible.description: gridded ? Lang.t("Takt %1 von %2", "Bar %1 of %2").arg(bar + 1).arg(shape.bars.length)
        : timeText(at)
    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property int beats: 4
        readonly property int group: 4
        readonly property int section: 16
        readonly property int seconds: 60
        // Seconds the drawn time may run from the player's.
        readonly property real slack: 0.3
        // Behind the player: the share of the gap each report takes back. Ahead of it: how much
        // slower the drawn time runs, for a bar once begun must not go back.
        readonly property real pull: 0.25
        readonly property real runIn: 0.9
        // Below this width only the number is told.
        readonly property real small: 200
        // Shares of the width: radii from the middle.
        readonly property real face: 0.23
        readonly property real ring: 0.318
        readonly property real shortest: 0.02
        readonly property real longest: 0.126
        readonly property real rim: 0.474
        // Gaps after a group and after a section, shares of the width and pixels at least.
        readonly property real groupGap: 0.011
        readonly property real sectionGap: 0.03
        // Half the wedge's angle at least, in radians.
        readonly property real wedge: 0.075
        // The rail of the sections and the dots of the minute, shares of the width.
        readonly property real rail: 0.3
        readonly property real dots: 0.262
    }

    // The last bar that began before `time`, the first one before that.
    function barAt(time) {
        var bars = shape.bars
        var low = 0
        var high = bars.length - 1
        while (low < high) {
            var mid = (low + high + 1) >> 1
            if (bars[mid] <= time) {
                low = mid
            } else {
                high = mid - 1
            }
        }
        return low
    }

    function beatAt(time, index) {
        var bars = shape.bars
        if (time < bars[index]) {
            return 0
        }
        var long = index + 1 < bars.length ? bars[index + 1] - bars[index] : sizes.beats * 60 / shape.bpm
        return 1 + Math.min(sizes.beats - 1, Math.floor((time - bars[index]) / long * sizes.beats))
    }

    function timeText(time) {
        var all = Math.max(0, Math.floor(time))
        var rest = all % sizes.seconds
        return Math.floor(all / sizes.seconds) + (rest < 10 ? ":0" : ":") + rest
    }

    property bool complete: false
    property string askedFor: ""
    // The grid's load while it runs, else 0.
    property int request: 0
    // Once a song, and only for a clock that is seen.
    function ask() {
        if (complete && asks && seen && app && songId !== "" && shape.id !== songId && askedFor !== songId) {
            askedFor = songId
            request = app.loadGrid(songId)
        }
    }
    Connections {
        target: clock.app
        function onLoaded(id) {
            if (id === clock.request) {
                clock.request = 0
            }
        }
    }
    onAsksChanged: ask()
    onSeenChanged: ask()
    onSongIdChanged: {
        grown = 0
        request = 0
        ask()
    }
    Component.onCompleted: {
        complete = true
        ask()
    }

    onPositionChanged: {
        if (!running || calm || Math.abs(at - position) > sizes.slack) {
            at = position
        } else if (at < position) {
            at += (position - at) * sizes.pull
        }
        ahead = Math.max(0, at - position)
    }
    // Standing still no step repaints: a seek and a grid that came show all the same.
    onAtChanged: {
        if (!running) {
            repaint()
        }
    }
    onShapeChanged: repaint()
    onGriddedChanged: {
        grown = 0
        repaint()
    }

    function advance(seconds) {
        var back = Math.min(ahead, seconds * sizes.pull)
        ahead -= back
        at = calm ? position : Math.min(position + sizes.slack, at + seconds - back)
        grown = Math.min(1, grown + seconds / sizes.runIn)
    }

    // The colour of what was played: the cover's, light enough for the dark ground.
    function litColour() {
        if (tint.a === 0 || tint.hslHue < 0) {
            return KantePalette.dark.accent
        }
        return Qt.hsla(tint.hslHue, Math.max(0.55, tint.hslSaturation), Math.max(0.62, tint.hslLightness), 1)
    }

    // How solid a mark at `share` of the ring is while it runs in.
    function shown(share) {
        return running && !calm ? Sound.clamp((grown * 1.2 - share) / 0.2) : 1
    }

    // A piece of the ring from angle `from` to `to`; `cut` slants its outer edge.
    function sector(ctx, c, inner, outer, from, to, cut) {
        ctx.beginPath()
        ctx.moveTo(c + Math.cos(from) * inner, c + Math.sin(from) * inner)
        ctx.lineTo(c + Math.cos(from) * outer, c + Math.sin(from) * outer)
        ctx.lineTo(c + Math.cos(to) * (outer - cut), c + Math.sin(to) * (outer - cut))
        ctx.lineTo(c + Math.cos(to) * inner, c + Math.sin(to) * inner)
        ctx.closePath()
        ctx.fill()
    }

    // Where each of `count` marks lies: {from: [angle], step}, a gap after each `group` and a
    // wider one after each `section` and before 12.
    function layout(w, count, group, section) {
        var radius = w * (sizes.ring + sizes.longest / 2)
        var narrow = Math.max(1.5, w * sizes.groupGap) / radius
        var wide = Math.max(3.5, w * sizes.sectionGap) / radius
        var gaps = []
        var sum = 0
        for (var i = 0; i < count; i++) {
            var gap = i === count - 1 || (i + 1) % section === 0 ? wide : (i + 1) % group === 0 ? narrow : 0
            gaps.push(gap)
            sum += gap
        }
        // A very long song keeps most of the ring for its bars.
        var fit = Math.min(1, Math.PI * 0.6 / sum)
        var step = (2 * Math.PI - sum * fit) / count
        var from = []
        var angle = -Math.PI / 2 + gaps[count - 1] * fit / 2
        for (var k = 0; k < count; k++) {
            from.push(angle)
            angle += step + gaps[k] * fit
        }
        return { from: from, step: step }
    }

    function drawGround(ctx, w) {
        var p = KantePalette.dark
        ctx.fillStyle = p.ground
        ctx.fillRect(0, 0, w, w)
        var glow = ctx.createRadialGradient(w / 2, w / 2, w * sizes.face * 0.6, w / 2, w / 2, w * 0.66)
        glow.addColorStop(0, Qt.alpha(litColour(), 0.2 + 0.16 * pulse))
        glow.addColorStop(0.5, Qt.alpha(p.neutral, 0.07))
        glow.addColorStop(1, Qt.alpha(p.tag, 0.1))
        ctx.fillStyle = glow
        ctx.fillRect(0, 0, w, w)

        // Where the ring begins.
        var c = w / 2
        var tip = c - w * sizes.rim
        ctx.fillStyle = p.strongText
        ctx.beginPath()
        ctx.moveTo(c - w * 0.014, tip - w * 0.022)
        ctx.lineTo(c + w * 0.014, tip - w * 0.022)
        ctx.lineTo(c, tip)
        ctx.closePath()
        ctx.fill()
    }

    function drawBars(ctx, w) {
        var p = KantePalette.dark
        var lit = litColour()
        var ahead = Qt.alpha(p.mutedText, 0.34)
        var count = shape.bars.length
        var places = layout(w, count, sizes.group, sizes.section)
        var width = places.step * 0.82
        var inner = w * sizes.ring
        // Where a bar is wide enough, one corner is cut.
        var cut = width * inner > 3 ? w * 0.012 : 0
        for (var i = 0; i < count; i++) {
            // Squared: loud parts of a song differ little in amplitude.
            var loud = Math.pow(Sound.clamp(shape.loudness[i] || 0), 2)
            var long = w * (sizes.shortest + (sizes.longest - sizes.shortest) * loud)
            var from = places.from[i]
            ctx.globalAlpha = shown(i / count)
            ctx.fillStyle = i < bar ? lit : ahead
            sector(ctx, w / 2, inner, inner + long, from, from + width, Math.min(cut, long / 2))
        }
        ctx.globalAlpha = 1
        drawSections(ctx, w, places, width)
        drawWedge(ctx, w, places.from[bar] + width / 2, Math.max(sizes.wedge, places.step * 1.2))
    }

    // A rail under each 16 bars: the song's parts at a glance, the one now brightest.
    function drawSections(ctx, w, places, width) {
        var p = KantePalette.dark
        var count = shape.bars.length
        ctx.lineWidth = Math.max(1, w * 0.009)
        for (var i = 0; i < count; i += sizes.section) {
            var last = Math.min(count, i + sizes.section) - 1
            ctx.strokeStyle = bar > last ? Qt.alpha(litColour(), 0.6)
                : bar >= i ? p.strongText : Qt.alpha(p.mutedText, 0.28)
            ctx.beginPath()
            ctx.arc(w / 2, w / 2, w * sizes.rail, places.from[i], places.from[last] + width, false)
            ctx.stroke()
        }
    }

    // Twelve dots, five seconds each: what the hand reads against.
    function drawDots(ctx, w) {
        var p = KantePalette.dark
        var size = Math.max(1, w * 0.008)
        for (var i = 0; i < 12; i++) {
            var angle = i * Math.PI / 6 - Math.PI / 2
            ctx.fillStyle = Qt.alpha(p.info, i % 3 === 0 ? 0.8 : 0.35)
            ctx.fillRect(w / 2 + Math.cos(angle) * w * sizes.dots - size / 2,
                         w / 2 + Math.sin(angle) * w * sizes.dots - size / 2, size, size)
        }
    }

    // The bar now, over its neighbours: four pieces, one more with each beat.
    function drawWedge(ctx, w, middle, half) {
        var p = KantePalette.dark
        var c = w / 2
        var inner = w * (sizes.ring - 0.012)
        var outer = w * (sizes.rim + 0.012)
        var gap = Math.max(1, w * 0.007)
        var long = (outer - inner + gap) / sizes.beats
        var edge = Math.max(1, w * 0.008) / inner

        var reach = (inner + outer) / 2
        var x = c + Math.cos(middle) * reach
        var y = c + Math.sin(middle) * reach
        var glow = ctx.createRadialGradient(x, y, 0, x, y, w * 0.16)
        glow.addColorStop(0, Qt.alpha(p.strongText, 0.32))
        glow.addColorStop(1, Qt.alpha(p.strongText, 0))
        ctx.fillStyle = glow
        ctx.fillRect(0, 0, w, w)

        ctx.fillStyle = p.ground
        sector(ctx, c, inner - gap, outer + gap / 2, middle - half - edge, middle + half + edge, 0)
        for (var k = 0; k < sizes.beats; k++) {
            var from = inner + k * long
            var last = k === sizes.beats - 1
            ctx.fillStyle = k >= beatOfBar ? Qt.alpha(p.strongText, 0.2)
                : k === beatOfBar - 1 ? p.strongText : litColour()
            sector(ctx, c, from, from + long - gap, middle - half, middle + half, last ? w * 0.016 : 0)
        }
    }

    // Sixty seconds, every fifth longer; lit up to the one now.
    function drawSeconds(ctx, w) {
        var p = KantePalette.dark
        var lit = litColour()
        var places = layout(w, sizes.seconds, 5, 15)
        var width = places.step * 0.55
        var inner = w * sizes.ring
        var now = Math.floor(at % sizes.seconds)
        for (var i = 0; i < sizes.seconds; i++) {
            var long = w * sizes.longest * (i % 15 === 0 ? 0.85 : i % 5 === 0 ? 0.62 : 0.34)
            var from = places.from[i]
            ctx.globalAlpha = shown(i / sizes.seconds)
            ctx.fillStyle = i === now ? p.strongText : i < now ? lit : Qt.alpha(p.mutedText, 0.34)
            sector(ctx, w / 2, inner, inner + long, from, from + width, 0)
        }
        ctx.globalAlpha = 1
    }

    // A blade between the face and the ring, once round a minute.
    function drawHand(ctx, w) {
        var p = KantePalette.dark
        var c = w / 2
        var time = calm ? Math.floor(at) : at
        ctx.save()
        ctx.translate(c, c)
        ctx.rotate((time % sizes.seconds) / sizes.seconds * 2 * Math.PI)
        // Its root lies on the face, so it reads as a hand and not as an arrow.
        var root = -w * (sizes.face - 0.025)
        var tip = -w * (sizes.ring - 0.004)
        ctx.fillStyle = p.info
        ctx.beginPath()
        ctx.moveTo(-w * 0.019, root)
        ctx.lineTo(-w * 0.004, tip)
        ctx.lineTo(w * 0.008, tip + w * 0.014)
        ctx.lineTo(w * 0.019, root)
        ctx.closePath()
        ctx.fill()
        ctx.restore()
    }

    // The middle: an eight-cornered face that the bass swells.
    function drawFace(ctx, w) {
        var p = KantePalette.dark
        var c = w / 2
        var radius = w * sizes.face * (1 + 0.05 * pulse)
        ctx.beginPath()
        for (var i = 0; i < 8; i++) {
            var angle = (i + 0.5) * Math.PI / 4
            var x = c + Math.cos(angle) * radius
            var y = c + Math.sin(angle) * radius
            if (i === 0) {
                ctx.moveTo(x, y)
            } else {
                ctx.lineTo(x, y)
            }
        }
        ctx.closePath()
        ctx.fillStyle = Qt.darker(p.ground, 1.25)
        ctx.fill()
        ctx.strokeStyle = Qt.alpha(litColour(), 0.55 + 0.45 * pulse)
        ctx.lineWidth = Math.max(1, w * 0.006)
        ctx.stroke()
    }

    function draw(ctx, w, h) {
        drawGround(ctx, w)
        if (gridded) {
            drawBars(ctx, w)
        } else {
            drawSeconds(ctx, w)
        }
        drawFace(ctx, w)
        drawDots(ctx, w)
        drawHand(ctx, w)
    }

    component Said: Text {
        anchors.horizontalCenter: parent.horizontalCenter
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        color: KantePalette.dark.mutedText
    }

    Column {
        anchors.centerIn: parent

        Said {
            objectName: "clockOver"
            visible: clock.gridded && clock.width >= sizes.small
            text: Lang.t("Takt", "Bar")
            font.family: KanteStyle.monoFont(10, false).family
            font.pixelSize: Math.max(1, clock.width * 0.038)
        }
        Said {
            objectName: "clockBig"
            text: clock.gridded ? clock.bar + 1 : clock.timeText(clock.at)
            color: KantePalette.dark.strongText
            font.family: KanteStyle.headingFont(10).family
            font.bold: true
            font.pixelSize: Math.max(1, clock.width * (clock.gridded ? 0.15 : 0.12))
        }
        Said {
            objectName: "clockSmall"
            visible: clock.width >= sizes.small
            text: clock.gridded
                ? Lang.t("%1 Takte\n%2 BPM", "%1 bars\n%2 BPM").arg(clock.shape.bars.length).arg(Math.round(clock.shape.bpm))
                : clock.request > 0 ? Lang.t("Takte werden\ngezählt …", "Counting\nthe bars …")
                : clock.length > 0 ? Lang.t("von %1", "of %1").arg(clock.timeText(clock.length)) : ""
            font.family: KanteStyle.monoFont(10, false).family
            font.pixelSize: Math.max(1, clock.width * 0.034)
        }
    }
}
