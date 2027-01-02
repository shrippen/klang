import QtQuick
import QtQuick.Shapes
import Kante
import "visual.js" as Sound
import "lang.js" as Lang
import "tempo.js" as Tempo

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

    // Its own copy: the window has one grid, which others load for other songs.
    property var shape: ({ id: "", bpm: 0, bars: [], loudness: [], unsure: [] })
    readonly property bool gridded: songId !== "" && shape.id === songId && shape.bars.length > 1

    /** The time drawn: it runs on between the player's reports. */
    property real at: 0
    // Seconds drawn for each second that passes, and seconds since the last report.
    property real rate: 1
    property real since: 0
    // Song seconds per second heard.
    readonly property real tempo: app ? Tempo.ratio(JSON.parse(app.status)) : 1
    readonly property int bar: gridded ? barAt(at) : 0
    // Bars around which the count slipped, by index; from the first on, none has a number,
    // and no groups of bars are drawn.
    readonly property var unsure: gridded && shape.unsure ? shape.unsure : []
    readonly property bool counted: gridded && (unsure.length === 0 || bar < unsure[0])
    /** The beat of the bar, 1 to 4; 0 before the first bar and where beat one is not known. */
    readonly property int beatOfBar: gridded && unsure.indexOf(bar) < 0 ? beatAt(at, bar) : 0
    /** How far the bass pushes the middle. */
    readonly property real pulse: calm ? 0 : low
    /** How much of the ring has run in, 0..1; a still has run in. */
    property real grown: 0
    // [radians, speed] of the mark of the bar now; it glides from bar to bar.
    property var glide: [-Math.PI / 2, 0]
    property real mark: -Math.PI / 2

    readonly property var dark: KantePalette.dark
    readonly property real w: width
    readonly property real middle: width / 2
    readonly property color lit: litColour()

    Accessible.name: names.clock
    Accessible.description: counted ? Lang.t("Takt %1 von %2", "Bar %1 of %2").arg(bar + 1).arg(shape.bars.length)
        : timeText(at)
    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property int beats: 4
        readonly property int group: 4
        readonly property int section: 16
        readonly property int seconds: 60
        // Seconds off the player that are a jump, not a lag.
        readonly property real slack: 0.6
        // Seconds of lag made good per second, and the bounds of the drawn pace.
        readonly property real pull: 2
        readonly property real slowest: 0.7
        readonly property real fastest: 1.3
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
    readonly property int request: grids.request
    GridLoad {
        id: grids
        app: clock.app
        onAgain: {
            clock.askedFor = ""
            clock.ask()
        }
    }
    function take() {
        var grid = app ? JSON.parse(app.grid) : null
        if (grid && grid.id === songId) {
            shape = grid
        }
    }
    // Once a song, and only for a clock that is seen.
    function ask() {
        if (complete && asks && seen && app && songId !== "" && shape.id !== songId && askedFor !== songId) {
            askedFor = songId
            grids.load(songId)
        }
    }
    Connections {
        target: clock.app
        function onGridChanged() { clock.take() }
    }
    onAppChanged: take()
    onAsksChanged: ask()
    onSeenChanged: ask()
    onSongIdChanged: {
        grown = posed ? 1 : 0
        grids.drop()
        take()
        ask()
    }
    Component.onCompleted: {
        complete = true
        take()
        at = position
        if (posed) {
            grown = 1
        }
        ask()
    }

    onPositionChanged: {
        since = 0
        if (!live || calm || Math.abs(at - position) > sizes.slack) {
            at = position
            rate = 1
        }
    }
    onGriddedChanged: {
        grown = posed ? 1 : 0
        settleMark()
    }
    onBarChanged: {
        if (!running) {
            settleMark()
        }
    }
    onPlacesChanged: settleMark()

    // Without a step the mark stands where its bar is.
    function settleMark() {
        mark = places ? places.from[bar] + places.width / 2 : -Math.PI / 2
        glide = [mark, 0]
    }

    // The drawn time never goes back: it runs a little slower or faster to meet the player's.
    function run(seconds, sound) {
        var aim = 1
        // Where the player is now, before this step.
        var due = position + Math.min(since * tempo, sizes.slack)
        since += seconds
        if (sound === LiveDisplay.Step.Playing) {
            aim = Math.max(sizes.slowest, Math.min(sizes.fastest, 1 + (due - at) * sizes.pull))
        }
        rate = Sound.follow(rate, aim, seconds, 0.12, 0.12)
        at = Math.min(Math.max(at, position + sizes.slack), at + seconds * rate * pace * tempo)
    }

    function move(seconds, sound) {
        if (calm) {
            at = position
        } else {
            run(seconds, sound)
        }
        grown = Math.min(1, grown + seconds / sizes.runIn)
        if (calm) {
            settleMark()
        } else if (places) {
            mark = Sound.spring(glide, places.from[bar] + places.width / 2, seconds, 18)
        }
    }

    // The colour of what was played: the cover's, light enough for the dark ground.
    function litColour() {
        if (tint.a === 0 || tint.hslHue < 0) {
            return KantePalette.dark.accent
        }
        return Qt.hsla(tint.hslHue, Math.max(0.55, tint.hslSaturation), Math.max(0.62, tint.hslLightness), 1)
    }

    // A piece of the ring from angle `from` to `to` as a closed line; `cut` slants its outer edge.
    function sector(inner, outer, from, to, cut) {
        var c = middle
        function point(radius, angle) {
            return Qt.point(c + Math.cos(angle) * radius, c + Math.sin(angle) * radius)
        }
        return [point(inner, from), point(outer, from), point(outer - cut, to), point(inner, to), point(inner, from)]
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

    // Where the bars lie, {from, step, width}; null without a grid.
    readonly property var places: gridded && w > 0 ? barPlaces() : null
    function barPlaces() {
        var grouped = unsure.length === 0
        var out = layout(w, shape.bars.length, grouped ? sizes.group : 0, grouped ? sizes.section : 0)
        out.width = out.step * 0.82
        return out
    }

    // The ring's marks: the bars, or sixty seconds, every fifth longer.
    function marks() {
        if (w <= 0) {
            return []
        }
        var inner = w * sizes.ring
        var out = []
        if (!places) {
            var round = layout(w, sizes.seconds, 5, 15)
            for (var s = 0; s < sizes.seconds; s++) {
                var tall = w * sizes.longest * (s % 15 === 0 ? 0.85 : s % 5 === 0 ? 0.62 : 0.34)
                out.push(sector(inner, inner + tall, round.from[s], round.from[s] + round.step * 0.55, 0))
            }
            return out
        }
        // Where a bar is wide enough, one corner is cut.
        var cut = places.width * inner > 3 ? w * 0.012 : 0
        for (var i = 0; i < shape.bars.length; i++) {
            // Squared: loud parts of a song differ little in amplitude.
            var loud = Math.pow(Sound.clamp(shape.loudness[i] || 0), 2)
            var long = w * (sizes.shortest + (sizes.longest - sizes.shortest) * loud)
            out.push(sector(inner, inner + long, places.from[i], places.from[i] + places.width, Math.min(cut, long / 2)))
        }
        return out
    }
    readonly property var ringMarks: marks()
    readonly property int second: Math.floor(at % sizes.seconds)

    // The share of the round at angle `angle`.
    function share(angle) {
        return (angle + Math.PI / 2) / (2 * Math.PI)
    }

    // One colour of the ring's marks.
    component Marks: Shape {
        id: marked
        property color tint
        width: clock.w
        height: clock.w
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            strokeWidth: -1
            fillColor: marked.tint
            PathMultiline { paths: clock.ringMarks }
        }
    }
    component Sweep: ShaderEffect {
        property real until: 1
        property real soft: 0.002
        fragmentShader: "qrc:/klang/shaders/vis-sweep.frag.qsb"
    }
    component Glow: ShaderEffect {
        property size size: Qt.size(width, height)
        property point centre: Qt.point(width / 2, height / 2)
        property real from: 0
        property real to: width / 2
        property color inner
        property color middle
        property color outer
        fragmentShader: "qrc:/klang/shaders/vis-radial.frag.qsb"
    }
    // A filled piece of the ring.
    component Piece: ShapePath {
        property var line: []
        strokeColor: "transparent"
        strokeWidth: -1
        PathPolyline { path: line }
    }

    Rectangle {
        width: clock.w
        height: clock.w
        color: clock.dark.ground
    }
    Glow {
        width: clock.w
        height: clock.w
        from: clock.w * sizes.face * 0.6
        to: clock.w * 0.66
        inner: Qt.alpha(clock.lit, 0.2 + 0.16 * clock.pulse)
        middle: Qt.alpha(clock.dark.neutral, 0.07)
        outer: Qt.alpha(clock.dark.tag, 0.1)
    }

    // Where the ring begins.
    Shape {
        preferredRendererType: Shape.CurveRenderer
        Piece {
            readonly property real tip: clock.middle - clock.w * sizes.rim
            readonly property real half: clock.w * 0.014
            fillColor: clock.dark.strongText
            line: [Qt.point(clock.middle - half, tip - clock.w * 0.022), Qt.point(clock.middle + half, tip - clock.w * 0.022),
                   Qt.point(clock.middle, tip), Qt.point(clock.middle - half, tip - clock.w * 0.022)]
        }
    }

    // The ring: all marks to come, over them the played ones up to the mark now. It runs in.
    Item {
        width: clock.w
        height: clock.w
        layer.enabled: clock.running && !clock.calm && clock.grown < 1
        layer.effect: Sweep {
            until: clock.grown * 1.2
            soft: 0.2
        }

        Marks { tint: Qt.alpha(clock.dark.mutedText, 0.34) }
        Marks {
            tint: clock.lit
            layer.enabled: true
            layer.effect: Sweep { until: clock.places ? clock.share(clock.mark) : clock.second / sizes.seconds }
        }
        // The second now.
        Shape {
            visible: !clock.gridded && clock.ringMarks.length > clock.second
            preferredRendererType: Shape.CurveRenderer
            Piece {
                fillColor: clock.dark.strongText
                line: !clock.gridded && clock.ringMarks[clock.second] || []
            }
        }
    }

    // A rail under each 16 bars: the song's parts at a glance, the one now brightest.
    Repeater {
        model: clock.places && clock.unsure.length === 0 ? Math.ceil(clock.shape.bars.length / sizes.section) : 0
        Shape {
            id: rail
            required property int index
            readonly property int first: index * sizes.section
            readonly property int last: Math.min(clock.shape.bars.length, first + sizes.section) - 1
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: "transparent"
                capStyle: ShapePath.FlatCap
                strokeWidth: Math.max(1, clock.w * 0.009)
                strokeColor: clock.bar > rail.last ? Qt.alpha(clock.lit, 0.6)
                    : clock.bar >= rail.first ? clock.dark.strongText : Qt.alpha(clock.dark.mutedText, 0.28)
                PathAngleArc {
                    centerX: clock.middle
                    centerY: clock.middle
                    radiusX: clock.w * sizes.rail
                    radiusY: radiusX
                    startAngle: clock.places ? (clock.places.from[rail.first] || 0) * 180 / Math.PI : 0
                    sweepAngle: clock.places ? ((clock.places.from[rail.last] || 0) + clock.places.width
                        - (clock.places.from[rail.first] || 0)) * 180 / Math.PI : 0
                }
            }
        }
    }

    // The bar now, over its neighbours: four pieces, one more with each beat. Drawn at 12 and
    // turned to its bar.
    Item {
        id: wedge
        visible: clock.places !== null
        width: clock.w
        height: clock.w
        rotation: clock.mark * 180 / Math.PI + 90

        readonly property real inner: clock.w * (sizes.ring - 0.012)
        readonly property real outer: clock.w * (sizes.rim + 0.012)
        readonly property real gap: Math.max(1, clock.w * 0.007)
        readonly property real long: (outer - inner + gap) / sizes.beats
        readonly property real half: clock.places ? Math.max(sizes.wedge, clock.places.step * 1.2) : sizes.wedge
        readonly property real edge: Math.max(1, clock.w * 0.008) / Math.max(1, inner)
        readonly property real up: -Math.PI / 2

        Glow {
            x: clock.middle - width / 2
            y: clock.middle - (wedge.inner + wedge.outer) / 2 - height / 2
            width: clock.w * 0.32
            height: width
            inner: Qt.alpha(clock.dark.strongText, 0.32)
            middle: Qt.alpha(clock.dark.strongText, 0.16)
            outer: Qt.alpha(clock.dark.strongText, 0)
        }
        Shape {
            preferredRendererType: Shape.CurveRenderer
            Piece {
                fillColor: clock.dark.ground
                line: clock.sector(wedge.inner - wedge.gap, wedge.outer + wedge.gap / 2,
                                   wedge.up - wedge.half - wedge.edge, wedge.up + wedge.half + wedge.edge, 0)
            }
        }
        Repeater {
            model: sizes.beats
            Shape {
                id: beat
                required property int index
                readonly property real from: wedge.inner + index * wedge.long
                preferredRendererType: Shape.CurveRenderer
                Piece {
                    fillColor: beat.index >= clock.beatOfBar ? Qt.alpha(clock.dark.strongText, 0.2)
                        : beat.index === clock.beatOfBar - 1 ? clock.dark.strongText : clock.lit
                    Behavior on fillColor {
                        enabled: clock.running && !clock.calm
                        ColorAnimation { duration: 90 }
                    }
                    line: clock.sector(beat.from, beat.from + wedge.long - wedge.gap, wedge.up - wedge.half,
                                       wedge.up + wedge.half, beat.index === sizes.beats - 1 ? clock.w * 0.016 : 0)
                }
            }
        }
    }

    // The middle: an eight-cornered face that the bass swells.
    Shape {
        width: clock.w
        height: clock.w
        scale: 1 + 0.05 * clock.pulse
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: Qt.darker(clock.dark.ground, 1.25)
            strokeColor: Qt.alpha(clock.lit, 0.55 + 0.45 * clock.pulse)
            strokeWidth: Math.max(1, clock.w * 0.006)
            PathPolyline {
                path: {
                    var radius = clock.w * sizes.face
                    var out = []
                    for (var i = 0; i <= 8; i++) {
                        var angle = (i + 0.5) * Math.PI / 4
                        out.push(Qt.point(clock.middle + Math.cos(angle) * radius,
                                          clock.middle + Math.sin(angle) * radius))
                    }
                    return out
                }
            }
        }
    }

    // Twelve dots, five seconds each: what the hand reads against.
    Repeater {
        model: 12
        Rectangle {
            required property int index
            readonly property real angle: index * Math.PI / 6 - Math.PI / 2
            width: Math.max(1, clock.w * 0.008)
            height: width
            x: clock.middle + Math.cos(angle) * clock.w * sizes.dots - width / 2
            y: clock.middle + Math.sin(angle) * clock.w * sizes.dots - width / 2
            antialiasing: true
            color: Qt.alpha(clock.dark.info, index % 3 === 0 ? 0.8 : 0.35)
        }
    }

    // A blade between the face and the ring, once round a minute.
    Shape {
        width: clock.w
        height: clock.w
        rotation: ((clock.calm ? Math.floor(clock.at) : clock.at) % sizes.seconds) / sizes.seconds * 360
        preferredRendererType: Shape.CurveRenderer
        Piece {
            // Its root lies on the face, so it reads as a hand and not as an arrow.
            readonly property real root: clock.middle - clock.w * (sizes.face - 0.025)
            readonly property real tip: clock.middle - clock.w * (sizes.ring - 0.004)
            fillColor: clock.dark.info
            line: [Qt.point(clock.middle - clock.w * 0.019, root), Qt.point(clock.middle - clock.w * 0.004, tip),
                   Qt.point(clock.middle + clock.w * 0.008, tip + clock.w * 0.014),
                   Qt.point(clock.middle + clock.w * 0.019, root), Qt.point(clock.middle - clock.w * 0.019, root)]
        }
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
            visible: clock.counted && clock.width >= sizes.small
            text: Lang.t("Takt", "Bar")
            font.family: KanteStyle.monoFont(10, false).family
            font.pixelSize: Math.max(1, clock.width * 0.038)
        }
        Said {
            objectName: "clockBig"
            text: clock.counted ? clock.bar + 1 : clock.timeText(clock.at)
            color: KantePalette.dark.strongText
            font.family: KanteStyle.headingFont(10).family
            font.bold: true
            font.pixelSize: Math.max(1, clock.width * (clock.counted ? 0.15 : 0.12))
        }
        Said {
            objectName: "clockSmall"
            visible: clock.width >= sizes.small
            text: clock.gridded
                ? clock.unsure.length > 0 ? Lang.t("%1 BPM", "%1 BPM").arg(Math.round(clock.shape.bpm))
                : Lang.t("%1 Takte\n%2 BPM", "%1 bars\n%2 BPM").arg(clock.shape.bars.length).arg(Math.round(clock.shape.bpm))
                : clock.request > 0 ? Lang.t("Takte werden\ngezählt …", "Counting\nthe bars …")
                : clock.length > 0 ? Lang.t("von %1", "of %1").arg(clock.timeText(clock.length)) : ""
            font.family: KanteStyle.monoFont(10, false).family
            font.pixelSize: Math.max(1, clock.width * 0.034)
        }
    }
}
