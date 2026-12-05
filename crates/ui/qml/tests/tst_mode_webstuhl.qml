import QtQuick
import QtTest
import "data.js" as Data

// Webstuhl: the loom keeps its level whatever the number of set cells. (issue #46)
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Webstuhl"
        host: root

        // A weaving page whose column 0 has `n` set cells; returns the gains of the last scene.
        function gains(n) {
            var m = open("Webstuhl")
            m.app.catalog = Data.songs("w", 8)
            m.app.end("catalog", "ok", "")
            compare(m.page.lineup.length, m.page.threads)
            var rows = []
            for (var r = 0; r < m.page.threads; r++) {
                var row = []
                for (var c = 0; c < m.page.columns; c++) {
                    row.push(c === 0 && r < n)
                }
                rows.push(row)
            }
            m.page.pattern = rows
            m.page.weave()
            var scenes = m.app.calls.filter(function (c) { return c.kind === "scene" })
            return JSON.parse(scenes[scenes.length - 1].args[0]).map(function (p) { return p.gain })
        }

        // The old fault: every set cell sang at the full level, so a full column was 10-15 dB louder.
        function test_a_full_column_is_not_louder_than_a_single_thread() {
            var one = gains(1)
            var four = gains(4)
            compare(one[0], 0.8)
            fuzzyCompare(four[0], 0.8 / 2, 0.01)
            compare(four[4], 0)
        }
    }
}
