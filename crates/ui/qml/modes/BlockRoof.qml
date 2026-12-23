import QtQuick

// The roof: water tank, aerial, chimneys, washing. Painted when its
// size changes, never per frame.
Item {
    id: roof

    Canvas {
        id: paint
        anchors.fill: parent
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d")
            var w = width
            var h = height
            var u = h / 100
            var box = function (x, y, bw, bh, color) {
                c.fillStyle = color
                c.fillRect(x, y, bw, bh)
            }
            var line = function (x1, y1, x2, y2, color, thick) {
                c.strokeStyle = color
                c.lineWidth = thick
                c.beginPath()
                c.moveTo(x1, y1)
                c.lineTo(x2, y2)
                c.stroke()
            }
            c.clearRect(0, 0, w, h)

            // Water tank on stilts.
            var tx = w * 0.1
            line(tx + 4 * u, 84 * u, tx + 9 * u, 52 * u, "#241711", 3)
            line(tx + 44 * u, 84 * u, tx + 39 * u, 52 * u, "#241711", 3)
            line(tx + 6 * u, 74 * u, tx + 42 * u, 62 * u, "#241711", 1.5)
            box(tx, 24 * u, 48 * u, 34 * u, "#5a3b29")
            for (var s = 1; s < 6; s++) {
                line(tx + s * 8 * u, 24 * u, tx + s * 8 * u, 58 * u, "#3a2419", 1)
            }
            line(tx, 33 * u, tx + 48 * u, 33 * u, "#a58a72", 1.5)
            line(tx, 49 * u, tx + 48 * u, 49 * u, "#a58a72", 1.5)
            c.fillStyle = "#33211a"
            c.beginPath()
            c.moveTo(tx - 4 * u, 24 * u)
            c.lineTo(tx + 24 * u, 6 * u)
            c.lineTo(tx + 52 * u, 24 * u)
            c.fill()

            // Aerial.
            var ax = w * 0.44
            line(ax, 84 * u, ax, 8 * u, "#2a1f1c", 2)
            for (var a = 0; a < 4; a++) {
                var half = (16 - a * 3) * u
                line(ax - half, (14 + a * 9) * u, ax + half, (14 + a * 9) * u, "#2a1f1c", 1.5)
            }

            // Washing on the line.
            var from = w * 0.52
            var to = w * 0.8
            line(from, 40 * u, from, 84 * u, "#241711", 3)
            line(to, 40 * u, to, 84 * u, "#241711", 3)
            line(from, 44 * u, to, 46 * u, "#cbb89a", 1)
            var wash = ["#c9bba4", "#7c3f34", "#41605c", "#c9bba4", "#8a6a2c"]
            for (var n = 0; n < wash.length; n++) {
                var x = from + (n + 0.35) * (to - from) / wash.length
                box(x, 46 * u, (n % 2 ? 9 : 14) * u, (n % 3 ? 22 : 15) * u, wash[n])
            }

            // Chimneys.
            var stacks = [0.3, 0.84, 0.9]
            stacks.forEach(function (at, i) {
                var top = (46 + i * 6) * u
                box(w * at, top, 14 * u, 84 * u - top, "#5b3527")
                box(w * at - 2 * u, top, 18 * u, 5 * u, "#8d7260")
            })

            // The cornice, its corners cut.
            c.fillStyle = "#7a5f4d"
            c.beginPath()
            c.moveTo(0, 82 * u)
            c.lineTo(w - 9 * u, 82 * u)
            c.lineTo(w, 91 * u)
            c.lineTo(w, h)
            c.lineTo(0, h)
            c.fill()
            line(0, 82 * u, w - 9 * u, 82 * u, "#c4a988", 1.5)
            for (var d = 6 * u; d < w - 6 * u; d += 13 * u) {
                box(d, 92 * u, 6 * u, 8 * u, "#4a3429")
            }
        }
    }
}
