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
        // Half a side, as shares of the picture.
        readonly property real inner: 0.075
        readonly property real outer: 0.36
    }

    function start() {
        var out = []
        for (var i = 0; i < sizes.frames; i++) {
            out.push(i * sizes.twist)
        }
        return out
    }

    function advance(seconds) {
        if (calm) {
            return
        }
        if (beat) {
            turn += sizes.beatStep
        } else if (quiet > longQuiet) {
            turn += sizes.drift * Sound.clamp(level * 1.5) * seconds
        }
        angles = angles.map(function (angle, i) {
            var tau = sizes.quick + i * sizes.later
            return Sound.follow(angle, turn + i * sizes.twist, seconds, tau, tau)
        })
    }

    // A square of half side `a` around the origin, two corners cut.
    function frame(ctx, a) {
        var c = a * 0.42
        ctx.beginPath()
        ctx.moveTo(-a, -a)
        ctx.lineTo(a - c, -a)
        ctx.lineTo(a, -a + c)
        ctx.lineTo(a, a)
        ctx.lineTo(-a + c, a)
        ctx.lineTo(-a, a - c)
        ctx.closePath()
    }

    // White light in, warm colours out: it lies over the glass and adds to it.
    function drawRays(ctx, w, h) {
        var p = KantePalette.dark
        ctx.save()
        ctx.globalCompositeOperation = "lighter"
        var x = w / 2
        var y = h / 2
        var white = ctx.createLinearGradient(0, 0, x, 0)
        white.addColorStop(0, Qt.alpha(p.strongText, 0.12))
        white.addColorStop(1, Qt.alpha(p.strongText, 0.4 + 0.3 * level))
        ctx.fillStyle = white
        ctx.beginPath()
        ctx.moveTo(0, h * 0.62)
        ctx.lineTo(x, y - h * 0.006)
        ctx.lineTo(x, y + h * 0.006)
        ctx.lineTo(0, h * 0.645)
        ctx.closePath()
        ctx.fill()

        var colours = [p.negative, p.neutral, p.accent]
        for (var i = 0; i < colours.length; i++) {
            var fan = ctx.createLinearGradient(x, 0, w, 0)
            fan.addColorStop(0, Qt.alpha(colours[i], 0.4 + 0.3 * level))
            fan.addColorStop(1, Qt.alpha(colours[i], 0.08))
            ctx.fillStyle = fan
            ctx.beginPath()
            ctx.moveTo(x, y)
            ctx.lineTo(w, h * (0.66 - i * 0.1))
            ctx.lineTo(w, h * (0.745 - i * 0.1))
            ctx.closePath()
            ctx.fill()
        }
        ctx.restore()
    }

    function drawFrame(ctx, w, i) {
        var p = KantePalette.dark
        var out = i / (sizes.frames - 1)
        var breath = 1 + low * (0.16 - 0.08 * out)
        var a = w * (sizes.inner + (sizes.outer - sizes.inner) * Math.pow(out, 1.15)) * breath
        var rad = angles[i] * Math.PI / 180
        var bright = (0.95 - out * 0.45) * (0.75 + 0.25 * Sound.clamp(level * 2))

        ctx.save()
        ctx.translate(w / 2, w / 2)
        ctx.rotate(rad)

        // Glass: each frame lays a pane over the ones outside it, warm and dark by turns, so
        // the steps read as facets.
        frame(ctx, a)
        ctx.fillStyle = i % 2 ? Qt.alpha(p.negative, 0.11) : Qt.alpha(p.ground, 0.3)
        ctx.fill()
        var shine = ctx.createLinearGradient(-a, -a, a, a)
        shine.addColorStop(0, Qt.alpha(p.accent, 0.16 * bright))
        shine.addColorStop(0.5, Qt.alpha(p.accent, 0))
        ctx.fillStyle = shine
        ctx.fill()

        // The light's colours, a little apart.
        var split = [[p.negative, 1.03, -0.028], [p.neutral, 1, 0], [p.accent, 0.97, 0.028]]
        for (var k = 0; k < split.length; k++) {
            ctx.save()
            ctx.rotate(split[k][2])
            frame(ctx, a * split[k][1])
            ctx.strokeStyle = Qt.alpha(split[k][0], k === 1 ? bright : bright * 0.7)
            ctx.lineWidth = Math.max(0.6, w * (k === 1 ? 0.01 : 0.004))
            ctx.stroke()
            ctx.restore()
        }
        // Sparing cyan.
        if (i === 2 || i === 6) {
            ctx.rotate(-0.08)
            frame(ctx, a * 0.93)
            ctx.strokeStyle = Qt.alpha(p.info, bright * 0.8)
            ctx.lineWidth = Math.max(0.7, w * 0.003)
            ctx.stroke()
        }
        ctx.restore()
    }

    function draw(ctx, w, h) {
        var p = KantePalette.dark
        ctx.fillStyle = p.ground
        ctx.fillRect(0, 0, w, h)
        var glow = ctx.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, w * 0.62)
        glow.addColorStop(0, Qt.tint(Qt.alpha(p.neutral, 0.28 + 0.3 * low), Qt.alpha(tint, tint.a * 0.4)))
        glow.addColorStop(0.55, Qt.alpha(p.tag, 0.12))
        glow.addColorStop(1, Qt.alpha(p.ground, 0))
        ctx.fillStyle = glow
        ctx.fillRect(0, 0, w, h)

        for (var i = sizes.frames - 1; i >= 0; i--) {
            drawFrame(ctx, w, i)
        }
        drawRays(ctx, w, h)

        // The stone in the middle.
        var r = w * (0.035 + 0.015 * low)
        var core = ctx.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, r * 4)
        core.addColorStop(0, Qt.alpha(p.strongText, 0.75 + 0.25 * level))
        core.addColorStop(0.25, Qt.alpha(p.accent, 0.5))
        core.addColorStop(1, Qt.alpha(p.neutral, 0))
        ctx.fillStyle = core
        ctx.fillRect(w / 2 - r * 4, h / 2 - r * 4, r * 8, r * 8)
        ctx.save()
        ctx.translate(w / 2, h / 2)
        ctx.rotate((angles[0] + 45) * Math.PI / 180)
        frame(ctx, r * 0.8)
        ctx.fillStyle = p.strongText
        ctx.fill()
        ctx.restore()
    }
}
