import QtQuick
import Kante
import "visual.js" as Sound

// Night city: each house is a pitch, lows at the left, and stands as high as it is loud; the
// louder all of it, the more windows are lit. A tram crosses, a beat at a time.
//
//     .  ◓   ▗▖     .
//     ▗█▖ ▗▄ ██ ▗▖▗▄
//   ──[▪▪▪▪]──────────   16 beats from one side to the other
VisualDisplay {
    id: night

    /** The houses, 0..1: up at once, down slowly. */
    property var heights: Sound.zeros(sizes.houses)
    /** Where the tram is on its way across, 0..1. */
    property real tramAt: 0.62
    property real tramGoal: tramAt
    readonly property bool tramShown: !calm
    /** The windows' light. */
    property real glow: 0

    Accessible.name: names.night
    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property int houses: 12
        readonly property real fall: 0.45
        readonly property int beatsAcross: 16
        // Without beats the tram drifts, at most this share of its way a second.
        readonly property real drift: 0.09
        // Shares of the height.
        readonly property real street: 0.85
        readonly property real track: 0.945
        readonly property real least: 0.1
        readonly property real most: 0.52
    }

    function advance(seconds) {
        var next = []
        for (var i = 0; i < sizes.houses; i++) {
            // The highs are weaker in any music: lifted, so the right side lives too.
            var heard = Sound.clamp(Math.pow(Sound.band(spectrum, i, sizes.houses), 1.4) * (1.15 + i * 0.06))
            var held = heights[i] - sizes.fall * seconds
            next.push(heard > heights[i] ? Sound.follow(heights[i], heard, seconds, 0.07, 0.07) : Math.max(heard, held))
        }
        heights = next
        glow = Sound.follow(glow, Sound.clamp(level * 1.8), seconds, 0.3, 0.7)

        if (beat) {
            tramGoal += 1 / sizes.beatsAcross
        } else if (quiet > longQuiet) {
            tramGoal += seconds * level * sizes.drift
        }
        tramAt = Sound.follow(tramAt, tramGoal, seconds, 0.16, 0.16)
        if (tramAt >= 1) {
            tramAt -= 1
            tramGoal -= 1
        }
    }

    // Dusk, or night in the cover's colour.
    function drawSky(ctx, w, h) {
        var p = KantePalette.dark
        var mid = Qt.tint(Qt.darker(p.tag, 2.2), Qt.alpha(tint, tint.a * 0.55))
        var low = Qt.tint(Qt.darker(p.neutral, 1.25), Qt.alpha(tint, tint.a * 0.35))
        var sky = ctx.createLinearGradient(0, 0, 0, h * sizes.street)
        sky.addColorStop(0, p.ground)
        sky.addColorStop(0.45, mid)
        sky.addColorStop(0.82, low)
        sky.addColorStop(1, p.accent)
        ctx.fillStyle = sky
        ctx.fillRect(0, 0, w, h)

        ctx.fillStyle = p.strongText
        for (var s = 0; s < 46; s++) {
            var size = Math.max(1, w * (0.002 + 0.004 * Sound.hash(s + 7)))
            ctx.globalAlpha = 0.15 + 0.5 * Sound.hash(s + 3)
            ctx.fillRect(Sound.hash(s) * w, Sound.hash(s + 91) * h * 0.34, size, size)
        }
        ctx.globalAlpha = 1
    }

    // A low sun with slits, a little brighter with the sound.
    function drawSun(ctx, w, h) {
        var p = KantePalette.dark
        var r = w * 0.21
        var x = w * 0.64
        var y = h * 0.39
        var halo = ctx.createRadialGradient(x, y, r * 0.6, x, y, r * 2.4)
        halo.addColorStop(0, Qt.alpha(p.neutral, 0.35 + 0.2 * glow))
        halo.addColorStop(1, Qt.alpha(p.neutral, 0))
        ctx.fillStyle = halo
        ctx.fillRect(0, 0, w, h * sizes.street)

        var disc = ctx.createLinearGradient(0, y - r, 0, y + r)
        disc.addColorStop(0, p.accent)
        disc.addColorStop(0.55, p.neutral)
        disc.addColorStop(1, p.negative)
        ctx.fillStyle = disc
        var strips = 18
        // Half the disc's width at height `at`.
        function half(at) { return Math.sqrt(Math.max(0, r * r - (at - y) * (at - y))) }
        for (var i = 0; i < strips; i++) {
            var height = 2 * r / strips
            // Slits from the middle down, wider each.
            var gap = i > strips * 0.4 ? height * (0.1 + (i - strips * 0.4) / strips) : 0
            var top = y - r + height * i + gap
            var bottom = y - r + height * (i + 1) + (gap ? 0 : 0.5)
            ctx.beginPath()
            ctx.moveTo(x - half(top), top)
            ctx.lineTo(x + half(top), top)
            ctx.lineTo(x + half(bottom), bottom)
            ctx.lineTo(x - half(bottom), bottom)
            ctx.closePath()
            ctx.fill()
        }
    }

    // The town behind, standing still in the haze.
    function drawFar(ctx, w, h) {
        var p = KantePalette.dark
        var blocks = 19
        for (var i = 0; i < blocks; i++) {
            var height = h * (0.1 + 0.26 * Sound.hash(i + 40))
            var x = i * w / blocks
            var top = h * sizes.street - height
            ctx.fillStyle = Qt.alpha(Qt.darker(p.tag, 2.3), 0.8)
            ctx.fillRect(x, top, w / blocks + 1, height)
            // A few windows far off, always on.
            ctx.fillStyle = Qt.alpha(p.accent, 0.35)
            for (var k = 0; k < 6; k++) {
                if (Sound.hash(i * 31 + k) < 0.4) {
                    ctx.fillRect(x + w / blocks * (0.2 + 0.4 * (k % 2)), top + h * 0.02 * (1 + (k >> 1)),
                                 Math.max(1, w * 0.006), Math.max(1, h * 0.006))
                }
            }
        }
    }

    // The line of a roof whose corners are cut by `left` and `right`.
    function roof(ctx, x, top, width, left, right) {
        ctx.moveTo(x, top + left)
        ctx.lineTo(x + left, top)
        ctx.lineTo(x + width - right, top)
        ctx.lineTo(x + width, top + right)
    }

    // One house with a cut corner and its windows.
    function drawHouse(ctx, w, h, i) {
        var p = KantePalette.dark
        var slot = w / sizes.houses
        var gap = Math.max(1, slot * 0.1)
        var x = i * slot + gap / 2
        var width = slot - gap
        var tall = h * (sizes.least + sizes.most * heights[i])
        var top = h * sizes.street - tall
        var c = width * 0.3
        var left = Sound.hash(i + 2) < 0.5

        ctx.beginPath()
        roof(ctx, x, top, width, left ? c : 0, left ? 0 : c)
        ctx.lineTo(x + width, h * sizes.street)
        ctx.lineTo(x, h * sizes.street)
        ctx.closePath()
        var wall = ctx.createLinearGradient(0, top, 0, h * sizes.street)
        wall.addColorStop(0, Qt.tint(p.ground, Qt.alpha(p.tag, 0.22)))
        wall.addColorStop(1, p.ground)
        ctx.fillStyle = wall
        ctx.fill()

        // The evening sun on the roof's edge.
        ctx.strokeStyle = Qt.alpha(p.neutral, 0.9)
        ctx.lineWidth = Math.max(1, w * 0.004)
        ctx.beginPath()
        roof(ctx, x, top, width, left ? c : 0, left ? 0 : c)
        ctx.stroke()

        // Antennas with a steady lamp.
        if (i % 4 === 1) {
            ctx.fillStyle = p.ground
            ctx.fillRect(x + width * 0.6, top - h * 0.05, Math.max(1, w * 0.004), h * 0.05)
            ctx.fillStyle = p.negative
            ctx.fillRect(x + width * 0.6 - w * 0.003, top - h * 0.056, w * 0.01, w * 0.01)
        }

        var across = i % 3 === 0 ? 3 : 2
        var cell = width / (across + 0.5)
        var step = Math.max(3, h * 0.027)
        for (var row = 0, y = top + c + step * 0.3; y < h * sizes.street - step; row++, y += step) {
            for (var k = 0; k < across; k++) {
                var n = i * 997 + row * 13 + k
                // Each window has its own threshold and comes on softly.
                var lit = Sound.clamp((0.1 + 0.8 * glow - Sound.hash(n)) * 7)
                if (lit <= 0) {
                    continue
                }
                var warm = Sound.hash(n + 5)
                ctx.globalAlpha = lit * (0.65 + 0.35 * Sound.hash(n + 9))
                ctx.fillStyle = warm < 0.68 ? p.accent : warm < 0.94 ? p.neutral : p.info
                ctx.fillRect(x + cell * (k + 0.35), y, cell * 0.55, step * 0.52)
            }
        }
        ctx.globalAlpha = 1
    }

    // The wet street mirrors the houses' light.
    function drawStreet(ctx, w, h) {
        var p = KantePalette.dark
        var street = h * sizes.street
        ctx.fillStyle = p.ground
        ctx.fillRect(0, street, w, h - street)
        var slot = w / sizes.houses
        var dashes = 9
        for (var i = 0; i < sizes.houses; i++) {
            var reach = 0.4 + 0.6 * Sound.clamp(heights[i] * 1.6)
            var centre = i * slot + slot / 2
            for (var d = 0; d < dashes * reach; d++) {
                var n = i * 53 + d
                var wide = slot * (0.25 + 0.6 * Sound.hash(n))
                ctx.fillStyle = Qt.alpha(Sound.hash(n + 2) < 0.7 ? p.accent : p.neutral,
                                         (0.2 + 0.35 * glow) * (1 - d / dashes))
                ctx.fillRect(centre - wide / 2 + slot * 0.25 * (Sound.hash(n + 4) - 0.5),
                             street + (h - street) * (d + 0.5) / dashes, wide, Math.max(1, h * 0.004))
            }
        }
        ctx.fillStyle = Qt.alpha(p.neutral, 0.7)
        ctx.fillRect(0, street, w, Math.max(1, h * 0.004))
    }

    function drawTram(ctx, w, h) {
        var p = KantePalette.dark
        var rail = h * sizes.track
        ctx.fillStyle = Qt.alpha(p.strongText, 0.25)
        ctx.fillRect(0, rail, w, Math.max(1, h * 0.004))
        if (!tramShown) {
            return
        }
        var length = w * 0.3
        var tall = h * 0.082
        var x = tramAt * (w + length) - length
        var y = rail - tall - h * 0.008
        var c = tall * 0.35

        var beam = ctx.createLinearGradient(x + length, 0, x + length + w * 0.22, 0)
        beam.addColorStop(0, Qt.alpha(p.strongText, 0.4))
        beam.addColorStop(1, Qt.alpha(p.strongText, 0))
        ctx.fillStyle = beam
        ctx.beginPath()
        ctx.moveTo(x + length, y + tall * 0.6)
        ctx.lineTo(x + length + w * 0.22, rail - tall * 0.7)
        ctx.lineTo(x + length + w * 0.22, rail)
        ctx.closePath()
        ctx.fill()

        ctx.strokeStyle = Qt.alpha(p.strongText, 0.45)
        ctx.lineWidth = Math.max(1, w * 0.004)
        ctx.beginPath()
        ctx.moveTo(x + length * 0.45, y)
        ctx.lineTo(x + length * 0.55, y - h * 0.025)
        ctx.lineTo(x + length * 0.45, y - h * 0.045)
        ctx.moveTo(0, y - h * 0.045)
        ctx.lineTo(w, y - h * 0.045)
        ctx.stroke()

        ctx.fillStyle = p.neutral
        ctx.beginPath()
        ctx.moveTo(x, y)
        ctx.lineTo(x + length - c, y)
        ctx.lineTo(x + length, y + c)
        ctx.lineTo(x + length, y + tall)
        ctx.lineTo(x + c, y + tall)
        ctx.lineTo(x, y + tall - c)
        ctx.closePath()
        ctx.fill()

        ctx.fillStyle = p.strongText
        for (var i = 0; i < 6; i++) {
            ctx.fillRect(x + length * (0.07 + i * 0.145), y + tall * 0.18, length * 0.105, tall * 0.4)
        }
        ctx.fillStyle = p.ground
        for (var k = 0; k < 4; k++) {
            ctx.fillRect(x + length * [0.1, 0.22, 0.68, 0.8][k], y + tall, length * 0.09, h * 0.008)
        }
    }

    function draw(ctx, w, h) {
        drawSky(ctx, w, h)
        drawSun(ctx, w, h)
        drawFar(ctx, w, h)
        drawStreet(ctx, w, h)
        for (var i = 0; i < sizes.houses; i++) {
            drawHouse(ctx, w, h, i)
        }
        drawTram(ctx, w, h)
    }
}
