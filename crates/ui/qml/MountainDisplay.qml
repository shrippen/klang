import QtQuick
import Kante
import "visual.js" as Sound

// Mountains: each ridge is the spectrum of a moment, lows at the left. The newest stands in
// front and hides what is behind it; the older ones run into the warm haze. A ridge born on a
// beat is drawn stronger: the rhythm runs away too.
//
//        ___/\__        <- old
//     __/  /\   \__
//   _/ /\_/  \_    \_   <- now
VisualDisplay {
    id: mountains

    /** Newest first: {points: [0..1], beat: 0..1}. The first one is still being heard. */
    property var ridges: still()
    /** Seconds since the newest left the front. */
    property real age: 0
    /** Rows born so far. */
    property int born: 0
    readonly property real rowSeconds: calm ? 0.5 : 0.14
    /** Rows scrolled so far, fractions too. */
    readonly property real travel: born + age / rowSeconds
    // [height, speed] of each point of the front ridge; the beat's swell and what drives it.
    property var springs: still()[0].points.map(function (v) { return [v, 0] })
    property var swell: [0, 0]
    property real kick: 0

    readonly property var dark: KantePalette.dark

    Accessible.name: names.mountains
    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property int rows: 18
        readonly property int points: 56
        // Shares of the height.
        readonly property real horizon: 0.36
        readonly property real front: 0.94
        readonly property real tallest: 0.36
        // How much smaller the farthest row is.
        readonly property real depth: 2.4
    }

    // Low hills before any sound: the picture is never empty.
    function still() {
        var out = []
        for (var r = 0; r < sizes.rows; r++) {
            var points = []
            for (var i = 0; i < sizes.points; i++) {
                var t = i / (sizes.points - 1)
                var roll = Math.sin(t * 9 + r * 0.7) * 0.5 + 0.5
                points.push(Math.pow(Math.sin(Math.PI * t), 1.5) * (0.04 + 0.1 * roll + 0.05 * Sound.hash(r * 101 + i)))
            }
            out.push({ points: points, beat: 0 })
        }
        return out
    }

    // The spectrum as rock: flat at the edges, jagged, the highs lifted.
    function ridge(bands) {
        var points = []
        for (var i = 0; i < sizes.points; i++) {
            var t = i / (sizes.points - 1)
            // The topmost bins are mostly empty: left out, the range ends in rock.
            var heard = Math.pow(Sound.sample(bands, t * 0.82), 1.8) * (1 + t * 0.9)
            var edge = Math.pow(Math.sin(Math.PI * (0.03 + 0.94 * t)), 0.9)
            points.push(Sound.clamp(heard * edge * (0.8 + 0.4 * Sound.hash(i + 17))))
        }
        return points
    }

    // The front ridge follows the sound.
    function follow(seconds) {
        var now = ridge(spectrum)
        kick = beat ? 1 : kick * Math.exp(-seconds / 0.25)
        var points = []
        for (var i = 0; i < sizes.points; i++) {
            var rate = now[i] > springs[i][0] ? 24 : 12
            points.push(Sound.clamp(Sound.spring(springs[i], now[i], seconds, rate)))
        }
        var rows = ridges.slice()
        rows[0] = { points: points, beat: Sound.clamp(Sound.spring(swell, kick, seconds, 30)) }
        ridges = rows
        paint(0)
    }

    function move(seconds, sound) {
        if (sound === LiveDisplay.Step.Playing) {
            follow(seconds)
        }
        age += seconds * pace
        if (age < rowSeconds) {
            return
        }
        age %= rowSeconds
        born++
        var rows = ridges.slice()
        rows.unshift({ points: rows[0].points, beat: rows[0].beat })
        rows.length = sizes.rows
        ridges = rows
        paintAll()
    }

    function paint(row) {
        var item = drawn.itemAt(row)
        if (item) {
            item.show(ridges[row])
        }
    }
    function paintAll() {
        for (var i = 0; i < sizes.rows; i++) {
            paint(i)
        }
    }

    onPose: {
        var rows = []
        for (var r = 0; r < sizes.rows; r++) {
            var points = ridge(Sound.posedSpectrum(r * 0.6))
            rows.push({ points: points, beat: r % 5 === 2 ? 1 : 0 })
        }
        ridges = rows
        springs = rows[0].points.map(function (v) { return [v, 0] })
        paintAll()
    }

    // How near row `far` (0 front .. 1 back) stands.
    function near(far) {
        return (1 / (1 + sizes.depth * far) - 1 / (1 + sizes.depth)) / (1 - 1 / (1 + sizes.depth))
    }
    function footOf(far) {
        return height * (sizes.horizon + (sizes.front - sizes.horizon) * near(far))
    }
    // Between two rows they glide back, unless calm.
    function farOf(row) {
        return row <= 0 ? 0 : Sound.clamp((row - 1 + (calm ? 0 : age / rowSeconds)) / (sizes.rows - 1))
    }

    ShaderEffect {
        anchors.fill: parent
        property size size: Qt.size(width, height)
        property real horizon: sizes.horizon
        property real level: mountains.level
        property color ground: mountains.dark.ground
        property color high: Qt.tint(Qt.darker(mountains.dark.tag, 2.4),
                                     Qt.alpha(mountains.tint, mountains.tint.a * 0.4))
        property color glowing: Qt.darker(mountains.dark.neutral, 1.1)
        property color accent: mountains.dark.accent
        property color strong: mountains.dark.strongText
        property color warm: mountains.dark.neutral
        fragmentShader: "qrc:/klang/shaders/mountains-sky.frag.qsb"
    }

    Repeater {
        id: drawn
        model: sizes.rows
        onItemAdded: function (index) { mountains.paint(index) }

        // `far` 0 front .. 1 back: the rock darkens near and fades into the haze far.
        ShaderEffect {
            required property int index
            readonly property real far: mountains.farOf(index)
            readonly property real close: mountains.near(far)
            property real beat: 0
            property size size: Qt.size(width, height)
            property real offset: y
            property real pictureHeight: mountains.height
            property real wide: mountains.width * (0.62 + 0.5 * close)
            property real leftEdge: (mountains.width - wide) / 2
            property real foot: mountains.footOf(far)
            property real tall: mountains.height * sizes.tallest * (0.35 + 0.65 * close)
            property real line: Math.max(0.7, mountains.width * 0.0065 * (0.35 + 0.65 * close) * (1 + 0.7 * beat))
            property matrix4x4 m0
            property matrix4x4 m1
            property matrix4x4 m2
            property matrix4x4 m3
            property color haze: Qt.tint(mountains.dark.ground, Qt.alpha(mountains.dark.neutral, far * far * 0.75))
            property color rock: Qt.tint(haze, Qt.alpha(mountains.dark.negative, 0.3 * (1 - far)))
            readonly property color edge: far < 0.45
                ? Qt.tint(mountains.dark.accent, Qt.alpha(mountains.dark.neutral, far / 0.45))
                : Qt.tint(mountains.dark.neutral, Qt.alpha(mountains.dark.tag, (far - 0.45) / 0.55))
            property color ink: Qt.alpha(Qt.tint(edge, Qt.alpha(mountains.dark.strongText, 0.45 * beat)),
                                         1 - far * 0.6)

            function quad(points, from) {
                var v = []
                for (var i = from; i < from + 16; i++) {
                    v.push(points[i] || 0)
                }
                return Qt.matrix4x4(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7],
                                    v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15])
            }
            function show(row) {
                beat = row.beat
                m0 = quad(row.points, 0)
                m1 = quad(row.points, 16)
                m2 = quad(row.points, 32)
                m3 = quad(row.points, 48)
            }

            z: sizes.rows - index
            y: Math.floor(foot - tall - line)
            width: mountains.width
            // The row in front covers all below its own foot.
            height: Math.max(0, (index === 0 ? mountains.height
                : Math.ceil(mountains.footOf(mountains.farOf(index - 1))) + 2) - y)
            fragmentShader: "qrc:/klang/shaders/mountains-ridge.frag.qsb"
        }
    }
}
