import QtQuick
import QtQuick.Shapes
import Kante
import "visual.js" as Sound

// Night city: each house is a pitch, lows at the left, and stands as high as it is loud; the
// louder all of it, the more windows are lit. A tram crosses, as fast as the beat.
//
//     .  ◓   ▗▖     .
//     ▗█▖ ▗▄ ██ ▗▖▗▄
//   ──[▪▪▪▪]──────────   16 beats from one side to the other
VisualDisplay {
    id: night

    /** The houses, 0..1: up at once, down slowly. */
    property var heights: Sound.zeros(sizes.houses)
    // Where each house is heading, and [height, speed] of each.
    property var held: Sound.zeros(sizes.houses)
    property var springs: Sound.zeros(sizes.houses).map(function () { return [0, 0] })
    /** Where the tram is on its way across, 0..1. */
    property real tramAt: 0.62
    // Beats a second, as heard lately, and [ways a second, its change] of the tram.
    property real tempo: 0
    property var speed: [0, 0]
    readonly property bool tramShown: !calm
    /** The windows' light. */
    property real glow: 0
    property var glowSpring: [0, 0]

    readonly property var dark: KantePalette.dark
    readonly property real w: width
    readonly property real h: height
    readonly property real hair: Math.max(1, h * 0.004)

    Accessible.name: names.night
    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property int houses: 12
        readonly property real fall: 0.45
        readonly property int beatsAcross: 16
        // Seconds over which the beats are counted.
        readonly property real memory: 2
        // Without beats the tram drifts, at most this share of its way a second.
        readonly property real drift: 0.09
        // Shares of the height.
        readonly property real street: 0.85
        readonly property real track: 0.945
        readonly property real least: 0.1
        readonly property real most: 0.52
    }

    // The highs are weaker in any music: lifted, so the right side lives too.
    function heard(i) {
        return Sound.clamp(Math.pow(Sound.band(spectrum, i, sizes.houses), 1.4) * (1.15 + i * 0.06))
    }

    function raise(seconds) {
        var next = []
        for (var i = 0; i < sizes.houses; i++) {
            held[i] = Math.max(heard(i), held[i] - sizes.fall * seconds)
            next.push(Sound.clamp(Sound.spring(springs[i], held[i], seconds, 18)))
        }
        heights = next
    }

    // The tram's speed follows the beat slowly; without one, the sound.
    function drive(seconds) {
        tempo = tempo * Math.exp(-seconds / sizes.memory) + beat / sizes.memory
        var aim = quiet > longQuiet ? level * sizes.drift : Math.min(4, tempo) / sizes.beatsAcross
        Sound.spring(speed, aim, seconds, 2)
        tramAt = (tramAt + Math.max(0, speed[0]) * seconds * pace) % 1
    }

    function move(seconds, sound) {
        if (sound === LiveDisplay.Step.Playing) {
            raise(seconds)
            glow = Sound.clamp(Sound.spring(glowSpring, Sound.clamp(level * 1.8), seconds, 4))
        }
        drive(seconds)
    }

    onPose: {
        held = Sound.zeros(sizes.houses).map(function (zero, i) { return heard(i) })
        springs = held.map(function (value) { return [value, 0] })
        heights = held.slice()
        glow = 0.6
        glowSpring = [glow, 0]
    }

    // Dusk, or night in the cover's colour.
    Rectangle {
        width: night.w
        height: night.h * sizes.street
        gradient: Gradient {
            GradientStop { position: 0; color: night.dark.ground }
            GradientStop {
                position: 0.45
                color: Qt.tint(Qt.darker(night.dark.tag, 2.2), Qt.alpha(night.tint, night.tint.a * 0.55))
            }
            GradientStop {
                position: 0.82
                color: Qt.tint(Qt.darker(night.dark.neutral, 1.25), Qt.alpha(night.tint, night.tint.a * 0.35))
            }
            GradientStop { position: 1; color: night.dark.accent }
        }
    }
    Repeater {
        model: 46
        Rectangle {
            required property int index
            x: Sound.hash(index) * night.w
            y: Sound.hash(index + 91) * night.h * 0.34
            width: Math.max(1, night.w * (0.002 + 0.004 * Sound.hash(index + 7)))
            height: width
            color: night.dark.strongText
            opacity: 0.15 + 0.5 * Sound.hash(index + 3)
        }
    }

    // A low sun with slits, a little brighter with the sound.
    ShaderEffect {
        width: night.w
        height: night.h * sizes.street
        property size size: Qt.size(width, height)
        property point centre: Qt.point(night.w * 0.64, night.h * 0.39)
        property real radius: night.w * 0.21
        property color halo: Qt.alpha(night.dark.neutral, 0.35 + 0.2 * night.glow)
        property color upper: night.dark.accent
        property color middle: night.dark.neutral
        property color lower: night.dark.negative
        fragmentShader: "qrc:/klang/shaders/night-sun.frag.qsb"
    }

    // The town behind, standing still in the haze.
    Repeater {
        model: 19
        Rectangle {
            id: block
            required property int index
            x: index * night.w / 19
            y: night.h * sizes.street - height
            width: night.w / 19 + 1
            height: night.h * (0.1 + 0.26 * Sound.hash(index + 40))
            color: Qt.alpha(Qt.darker(night.dark.tag, 2.3), 0.8)

            // A few windows far off, always on.
            Repeater {
                model: 6
                Rectangle {
                    required property int index
                    visible: Sound.hash(block.index * 31 + index) < 0.4
                    x: night.w / 19 * (0.2 + 0.4 * (index % 2))
                    y: night.h * 0.02 * (1 + (index >> 1))
                    width: Math.max(1, night.w * 0.006)
                    height: Math.max(1, night.h * 0.006)
                    color: Qt.alpha(night.dark.accent, 0.35)
                }
            }
        }
    }

    // The wet street mirrors the houses' light.
    Rectangle {
        y: night.h * sizes.street
        width: night.w
        height: night.h - y
        color: night.dark.ground

        Repeater {
            model: sizes.houses
            Item {
                id: mirror
                required property int index
                readonly property real slot: night.w / sizes.houses
                readonly property real reach: 0.4 + 0.6 * Sound.clamp(night.heights[index] * 1.6)
                opacity: 0.2 + 0.35 * night.glow

                Repeater {
                    model: 9
                    Rectangle {
                        required property int index
                        readonly property int n: mirror.index * 53 + index
                        visible: index < 9 * mirror.reach
                        width: mirror.slot * (0.25 + 0.6 * Sound.hash(n))
                        height: night.hair
                        x: (mirror.index + 0.5) * mirror.slot - width / 2 + mirror.slot * 0.25 * (Sound.hash(n + 4) - 0.5)
                        y: (night.h * (1 - sizes.street)) * (index + 0.5) / 9
                        color: Sound.hash(n + 2) < 0.7 ? night.dark.accent : night.dark.neutral
                        opacity: 1 - index / 9
                    }
                }
            }
        }
        Rectangle {
            width: night.w
            height: night.hair
            color: Qt.alpha(night.dark.neutral, 0.7)
        }
    }

    // The houses, each with a cut corner, antennas with a steady lamp, and its windows.
    Repeater {
        model: sizes.houses
        Item {
            id: house
            required property int index
            readonly property real slot: night.w / sizes.houses
            readonly property real gap: Math.max(1, slot * 0.1)
            readonly property real tall: night.h * (sizes.least + sizes.most * night.heights[index])
            readonly property real cut: width * 0.3
            readonly property bool cutsLeft: Sound.hash(index + 2) < 0.5
            x: index * slot + gap / 2
            y: night.h * sizes.street - tall
            width: slot - gap
            height: tall

            Rectangle {
                visible: house.index % 4 === 1
                x: house.width * 0.6
                y: -night.h * 0.05
                width: Math.max(1, night.w * 0.004)
                height: night.h * 0.05
                antialiasing: true
                color: night.dark.ground
            }
            Rectangle {
                visible: house.index % 4 === 1
                x: house.width * 0.6 - night.w * 0.003
                y: -night.h * 0.056
                width: night.w * 0.01
                height: width
                antialiasing: true
                color: night.dark.negative
            }
            ShaderEffect {
                property real pad: Math.ceil(line)
                property size size: Qt.size(width, height)
                property real cutLeft: house.cutsLeft ? house.cut : 0
                property real cutRight: house.cutsLeft ? 0 : house.cut
                property real line: Math.max(1, night.w * 0.004)
                property real across: house.index % 3 === 0 ? 3 : 2
                property real rowStep: Math.max(3, night.h * 0.027)
                property real seed: house.index
                property real glow: night.glow
                property color roofWall: Qt.tint(night.dark.ground, Qt.alpha(night.dark.tag, 0.22))
                property color footWall: night.dark.ground
                property color roof: Qt.alpha(night.dark.neutral, 0.9)
                property color warm: night.dark.accent
                property color amber: night.dark.neutral
                property color cool: night.dark.info
                x: -pad
                y: -pad
                width: house.width + 2 * pad
                height: house.height + pad
                fragmentShader: "qrc:/klang/shaders/night-house.frag.qsb"
            }
        }
    }

    // The rail and the tram's wire.
    Rectangle {
        y: night.h * sizes.track
        width: night.w
        height: night.hair
        color: Qt.alpha(night.dark.strongText, 0.25)
    }
    Rectangle {
        visible: night.tramShown
        y: tram.roof - night.h * 0.045 - height / 2
        width: night.w
        height: Math.max(1, night.w * 0.004)
        antialiasing: true
        color: Qt.alpha(night.dark.strongText, 0.45)
    }

    // A layer, so it drives between two pixels.
    Item {
        id: tram
        readonly property real length: night.w * 0.3
        readonly property real tall: night.h * 0.082
        readonly property real roof: night.h * sizes.track - tall - night.h * 0.008
        readonly property real air: night.h * 0.05
        readonly property real cut: tall * 0.35
        visible: night.tramShown
        x: night.tramAt * (night.w + length) - length
        y: roof - air
        width: length + night.w * 0.22
        height: air + tall + night.h * 0.008
        layer.enabled: true
        layer.smooth: true

        Shape {
            y: tram.air
            preferredRendererType: Shape.CurveRenderer

            // The head light.
            ShapePath {
                strokeColor: "transparent"
                strokeWidth: -1
                fillGradient: LinearGradient {
                    x1: tram.length
                    y1: 0
                    x2: tram.length + night.w * 0.22
                    y2: 0
                    GradientStop { position: 0; color: Qt.alpha(night.dark.strongText, 0.4) }
                    GradientStop { position: 1; color: Qt.alpha(night.dark.strongText, 0) }
                }
                startX: tram.length
                startY: tram.tall * 0.6
                PathLine { x: tram.width; y: night.h * sizes.track - tram.roof - tram.tall * 0.7 }
                PathLine { x: tram.width; y: night.h * sizes.track - tram.roof }
                PathLine { x: tram.length; y: tram.tall * 0.6 }
            }
            ShapePath {
                strokeColor: Qt.alpha(night.dark.strongText, 0.45)
                strokeWidth: Math.max(1, night.w * 0.004)
                fillColor: "transparent"
                startX: tram.length * 0.45
                startY: 0
                PathLine { x: tram.length * 0.55; y: -night.h * 0.025 }
                PathLine { x: tram.length * 0.45; y: -night.h * 0.045 }
            }
            ShapePath {
                strokeColor: "transparent"
                strokeWidth: -1
                fillColor: night.dark.neutral
                startX: 0
                startY: 0
                PathLine { x: tram.length - tram.cut; y: 0 }
                PathLine { x: tram.length; y: tram.cut }
                PathLine { x: tram.length; y: tram.tall }
                PathLine { x: tram.cut; y: tram.tall }
                PathLine { x: 0; y: tram.tall - tram.cut }
                PathLine { x: 0; y: 0 }
            }
        }
        Repeater {
            model: 6
            Rectangle {
                required property int index
                x: tram.length * (0.07 + index * 0.145)
                y: tram.air + tram.tall * 0.18
                width: tram.length * 0.105
                height: tram.tall * 0.4
                color: night.dark.strongText
            }
        }
        Repeater {
            model: [0.1, 0.22, 0.68, 0.8]
            Rectangle {
                required property real modelData
                x: tram.length * modelData
                y: tram.air + tram.tall
                width: tram.length * 0.09
                height: night.h * 0.008
                color: night.dark.ground
            }
        }
    }
}
