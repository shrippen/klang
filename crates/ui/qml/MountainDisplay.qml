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

    /** Newest first: {points: [0..1], beat}. The first one is still being heard. */
    property var ridges: still()
    /** Seconds since the newest left the front. */
    property real age: 0
    readonly property real rowSeconds: calm ? 0.5 : 0.14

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
                var swell = Math.sin(t * 9 + r * 0.7) * 0.5 + 0.5
                points.push(Math.pow(Math.sin(Math.PI * t), 1.5) * (0.04 + 0.1 * swell + 0.05 * Sound.hash(r * 101 + i)))
            }
            out.push({ points: points, beat: false })
        }
        return out
    }

    // The spectrum as rock: flat at the edges, jagged, the highs lifted.
    function ridge() {
        var points = []
        for (var i = 0; i < sizes.points; i++) {
            var t = i / (sizes.points - 1)
            // The topmost bins are mostly empty: left out, the range ends in rock.
            var heard = Math.pow(Sound.sample(spectrum, t * 0.82), 1.8) * (1 + t * 0.9)
            var edge = Math.pow(Math.sin(Math.PI * (0.03 + 0.94 * t)), 0.9)
            points.push(Sound.clamp(heard * edge * (0.8 + 0.4 * Sound.hash(i + 17))))
        }
        return points
    }

    function advance(seconds) {
        var now = ridge()
        var front = ridges[0]
        var rows = ridges.slice()
        rows[0] = {
            points: now.map(function (v, i) { return Sound.follow(front.points[i], v, seconds, 0.05, 0.12) }),
            beat: front.beat || beat
        }
        age += seconds
        if (age >= rowSeconds) {
            age %= rowSeconds
            rows.unshift({ points: rows[0].points, beat: false })
            rows.length = sizes.rows
        }
        ridges = rows
    }

    function drawSky(ctx, w, h) {
        var p = KantePalette.dark
        var horizon = h * sizes.horizon
        var sky = ctx.createLinearGradient(0, 0, 0, h)
        sky.addColorStop(0, p.ground)
        sky.addColorStop(sizes.horizon * 0.55, Qt.tint(Qt.darker(p.tag, 2.4), Qt.alpha(tint, tint.a * 0.4)))
        sky.addColorStop(sizes.horizon, Qt.darker(p.neutral, 1.1))
        sky.addColorStop(1, p.ground)
        ctx.fillStyle = sky
        ctx.fillRect(0, 0, w, h)

        var r = w * 0.15
        var halo = ctx.createRadialGradient(w / 2, horizon, r * 0.5, w / 2, horizon, r * 3.2)
        halo.addColorStop(0, Qt.alpha(p.accent, 0.45 + 0.25 * level))
        halo.addColorStop(1, Qt.alpha(p.accent, 0))
        ctx.fillStyle = halo
        ctx.fillRect(0, 0, w, h)
        var sun = ctx.createLinearGradient(0, horizon - r, 0, horizon + r)
        sun.addColorStop(0, p.strongText)
        sun.addColorStop(0.4, p.accent)
        sun.addColorStop(1, p.neutral)
        ctx.fillStyle = sun
        ctx.beginPath()
        ctx.arc(w / 2, horizon - r * 0.35, r, 0, 2 * Math.PI)
        ctx.fill()
    }

    // `far` 0 front .. 1 back: the rock darkens near and fades into the haze far.
    function drawRidge(ctx, w, h, row, far) {
        var p = KantePalette.dark
        var near = (1 / (1 + sizes.depth * far) - 1 / (1 + sizes.depth)) / (1 - 1 / (1 + sizes.depth))
        var base = h * (sizes.horizon + (sizes.front - sizes.horizon) * near)
        var wide = w * (0.62 + 0.5 * near)
        var tall = h * sizes.tallest * (0.35 + 0.65 * near)
        var left = (w - wide) / 2
        var haze = Qt.tint(p.ground, Qt.alpha(p.neutral, far * far * 0.75))

        function trace() {
            for (var i = 0; i < sizes.points; i++) {
                ctx.lineTo(left + wide * i / (sizes.points - 1), base - tall * row.points[i])
            }
        }

        var rock = ctx.createLinearGradient(0, base - tall * 0.7, 0, base + h * 0.08)
        rock.addColorStop(0, Qt.tint(haze, Qt.alpha(p.negative, 0.3 * (1 - far))))
        rock.addColorStop(1, haze)
        ctx.fillStyle = rock
        ctx.beginPath()
        ctx.moveTo(-2, base)
        trace()
        ctx.lineTo(w + 2, base)
        ctx.lineTo(w + 2, h)
        ctx.lineTo(-2, h)
        ctx.closePath()
        ctx.fill()

        var line = far < 0.45 ? Qt.tint(p.accent, Qt.alpha(p.neutral, far / 0.45))
            : Qt.tint(p.neutral, Qt.alpha(p.tag, (far - 0.45) / 0.55))
        var lit = Qt.alpha(row.beat ? Qt.tint(line, Qt.alpha(p.strongText, 0.45)) : line, 1 - far * 0.6)
        // The line fades out at both feet: the ridges must not read as stripes.
        var fade = ctx.createLinearGradient(left, 0, left + wide, 0)
        fade.addColorStop(0, Qt.alpha(lit, 0))
        fade.addColorStop(0.16, lit)
        fade.addColorStop(0.84, lit)
        fade.addColorStop(1, Qt.alpha(lit, 0))
        ctx.strokeStyle = fade
        ctx.lineWidth = Math.max(0.7, w * 0.0065 * (0.35 + 0.65 * near) * (row.beat ? 1.7 : 1))
        ctx.lineJoin = "round"
        ctx.beginPath()
        trace()
        ctx.stroke()
    }

    function draw(ctx, w, h) {
        drawSky(ctx, w, h)
        // Between two rows they glide back, unless calm.
        var glide = calm ? 0 : age / rowSeconds
        for (var i = sizes.rows - 1; i > 0; i--) {
            drawRidge(ctx, w, h, ridges[i], (i - 1 + glide) / (sizes.rows - 1))
        }
        drawRidge(ctx, w, h, ridges[0], 0)
    }
}
