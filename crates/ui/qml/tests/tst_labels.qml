import QtQuick
import QtTest
import "../modes/labels.js" as Labels

// The placing of titles (modes/labels.js). The places expected are those of the rules the
// modes drew by before, with the same points and title widths.
Item {
    TestCase {
        name: "Labels"

        // Klangkarte: above, below, beside, then up to six rows further up or down.
        readonly property var mapSpots: [[0, -1], [0, 1], [1, 0], [-1, 0], [0, -2], [0, 2], [0, -3], [0, 3],
                                         [0, -4], [0, 4], [0, -5], [0, 5], [0, -6], [0, 6], [0, -7], [0, 7]]

        // A map from 40 to 520 both ways, font 12.
        function mapRule() {
            return { spots: mapSpots, h: 18, gapX: 9, gapY: 9, left: 40, right: 520, top: 40, bottom: 520,
                     full: Labels.Full.Last }
        }

        // Sternbild: a sky of 400 x 300, font 12.
        function skyRule() {
            return { spots: [[0, -1], [0, 1], [1, 0], [-1, 0]], h: 16, gapX: 10, gapY: 9,
                     left: 0, right: 400, top: 0, bottom: 300, full: Labels.Full.Last }
        }

        // Bonsai: a stage 300 wide, names 20 above their disc, dropped when in the way.
        function treeRule() {
            return { spots: [[0, -1]], h: 14, gapX: 0, gapY: 13, left: 0, right: 300,
                     top: -Infinity, bottom: Infinity, full: Labels.Full.Drop }
        }

        // [cx, cy, spot] per title, null where dropped.
        function places(points, widths, pad, rule, taken) {
            return points.map(function (p, i) {
                var box = Labels.place({ x: p[0], y: p[1] }, widths[i] + pad, rule, taken)
                return box ? [box.cx, box.cy, box.spot] : null
            })
        }

        // The listener and the sounding dots, as Klangkarte takes them.
        function mapTaken(me, points) {
            var taken = [{ x: me[0] - 10, y: me[1] - 14, w: 20, h: 24 }]
            points.forEach(function (p) { taken.push({ x: p[0] - 8, y: p[1] - 8, w: 16, h: 16 }) })
            return taken
        }

        function test_map_data() {
            return [
                { tag: "overlapping", me: [280, 300],
                  points: [[282, 296], [284, 298], [286, 300], [280, 294], [290, 296], [278, 302]],
                  widths: [60, 140, 90, 40, 110, 70],
                  want: [[282, 260, 4], [284, 334, 5], [286, 354, 7], [280, 240, 6], [357, 296, 2], [231, 302, 3]] },
                { tag: "edges", me: [280, 280],
                  points: [[40, 40], [520, 40], [40, 520], [520, 520], [280, 40], [520, 280]],
                  widths: [120, 120, 120, 120, 120, 120],
                  want: [[103, 58, 1], [457, 58, 1], [103, 502, 0], [457, 502, 0], [280, 58, 1], [457, 262, 0]] },
                { tag: "stacked", me: [280, 280],
                  points: [[280, 48], [281, 48], [282, 48], [283, 48], [284, 48], [285, 48]],
                  widths: [460, 460, 460, 460, 460, 460],
                  want: [[280, 66, 1], [281, 84, 5], [282, 102, 7], [283, 120, 9], [284, 138, 11], [285, 156, 13]] }
            ]
        }

        function test_map(d) {
            compare(places(d.points, d.widths, 6, mapRule(), mapTaken(d.me, d.points)), d.want)
        }

        function test_sky_data() {
            return [
                { tag: "overlapping",
                  points: [[200, 150], [204, 152], [198, 148], [202, 150], [200, 154], [206, 150]],
                  widths: [60, 140, 90, 40, 110, 70],
                  want: [[200, 133, 0], [204, 169, 1], [141, 148, 3], [234, 150, 2], [133, 154, 3], [159, 150, 3]] },
                { tag: "edges",
                  points: [[0, 0], [400, 0], [0, 300], [400, 300], [200, 0], [2, 3]],
                  widths: [120, 120, 120, 120, 120, 120],
                  want: [[62, 8, 0], [338, 8, 0], [62, 283, 0], [338, 283, 0], [200, 8, 0], [62, 8, 3]] }
            ]
        }

        function test_sky(d) {
            compare(places(d.points, d.widths, 4, skyRule(), []), d.want)
        }

        function test_tree() {
            var points = [[150, 100], [160, 104], [150, 114], [0, 200], [300, 200], [5, 205], [150, 86], [223, 100]]
            compare(places(points, [60, 60, 60, 80, 80, 50, 60, 70], 4, treeRule(), []),
                    [[150, 80, 0], null, [150, 94, 0], [42, 180, 0], [258, 180, 0], null, [150, 66, 0], [223, 80, 0]])
        }

        // With no free spot the last one is taken all the same, and it is taken up.
        function test_no_room() {
            var taken = [{ x: 0, y: 0, w: 600, h: 600 }]
            var box = Labels.place({ x: 280, y: 200 }, 66, mapRule(), taken)
            compare([box.cx, box.cy, box.spot], [280, 326, 15])
            compare(taken.length, 2)
        }

        function test_shorten() {
            var g = { measureText: function (t) { return { width: t.length * 7 } } }
            compare(Labels.shorten(g, "abcdefgh", 35), "abcd…")
            compare(Labels.shorten(g, "abcde", 35), "abcde")
            compare(Labels.shorten(g, "abc", 1), "…")
        }
    }
}
