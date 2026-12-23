import QtQuick
import Kante
import "visual.js" as Sound

// Prism: nested cut-corner frames. Every beat turns them a step, the inner ones first, so it
// runs outwards as a wave; the bass makes them breathe. A ray of light enters from the left and
// leaves them split into warm colours.
VisualDisplay {
    id: prism

    /** Degrees of the frames, inner first. */
    property var angles: start()
    /** Where they are turning to. */
    property real turn: 0
    // [angle, speed] of each frame.
    property var springs: start().map(function (angle) { return [angle, 0] })

    readonly property var dark: KantePalette.dark

    // The outer frames are slow to come to rest.
    settle: 2
    Accessible.name: names.prism
    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property int frames: 8
        readonly property real beatStep: 15
        // Degrees a second without beats, at full sound.
        readonly property real drift: 40
        // Degrees between two frames: a still picture is a spiral.
        readonly property real twist: 8
        // Seconds the inner frame takes, and how much longer each next one.
        readonly property real quick: 0.09
        readonly property real later: 0.05
    }

    function start() {
        var out = []
        for (var i = 0; i < sizes.frames; i++) {
            out.push(i * sizes.twist)
        }
        return out
    }

    function move(seconds, sound) {
        if (calm) {
            return
        }
        if (beat) {
            turn += sizes.beatStep * beat
        } else if (quiet > longQuiet && sound === LiveDisplay.Step.Playing) {
            turn += sizes.drift * Sound.clamp(level * 1.5) * seconds
        }
        angles = springs.map(function (state, i) {
            var rate = 2 / (sizes.quick + i * sizes.later)
            return Sound.spring(state, turn + i * sizes.twist, seconds, rate)
        })
    }

    function radians(from) {
        var a = angles
        var f = Math.PI / 180
        return Qt.vector4d(a[from] * f, a[from + 1] * f, a[from + 2] * f, a[from + 3] * f)
    }

    ShaderEffect {
        anchors.fill: parent
        property real level: prism.level
        property real low: prism.low
        property vector4d turns0: prism.radians(0)
        property vector4d turns1: prism.radians(4)
        property color ground: prism.dark.ground
        property color glowColour: Qt.tint(Qt.alpha(prism.dark.neutral, 0.28 + 0.3 * prism.low),
                                           Qt.alpha(prism.tint, prism.tint.a * 0.4))
        property color tag: prism.dark.tag
        property color negative: prism.dark.negative
        property color neutral: prism.dark.neutral
        property color accent: prism.dark.accent
        property color info: prism.dark.info
        property color strong: prism.dark.strongText
        fragmentShader: "qrc:/klang/shaders/prism.frag.qsb"
    }
}
