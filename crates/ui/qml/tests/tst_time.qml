import QtQuick
import QtTest
import "../time.js" as Time

// The one way a time is written (`Time.clock`).
TestCase {
    name: "Time"

    function test_clock_data() {
        return [
            { tag: "nothing", seconds: undefined, shown: "0:00" },
            { tag: "below zero", seconds: -3, shown: "0:00" },
            { tag: "minutes", seconds: 248, shown: "4:08" },
            { tag: "cut, not rounded", seconds: 59.6, shown: "0:59" },
            { tag: "last before an hour", seconds: 3599, shown: "59:59" },
            { tag: "an hour", seconds: 3600, shown: "1:00:00" },
            { tag: "longer", seconds: 4500, shown: "1:15:00" }
        ]
    }
    function test_clock(row) {
        compare(Time.clock(row.seconds), row.shown)
    }
}
