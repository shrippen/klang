import QtQuick
import Kante

// What the moving displays share: a clock that ticks only while there is sound to see, and the
// room for the marks of their axes.
//
//   ┌gutter┬─────────────┐
//   │  -12 │    plot     │
//   ├──────┴─────────────┤
//   └ foot ──────────────┘
Item {
    id: display

    /** The KlangApp object. */
    property var app
    /** A song is running (not paused, not stopped). */
    property bool live: false
    /** Milliseconds between two steps: about the pace of the levels. */
    property int interval: 33

    /** The clock ticks: only live and seen. */
    readonly property bool running: live && seen
    readonly property bool seen: visible
        && Window.visibility !== Window.Hidden && Window.visibility !== Window.Minimized
    // Music ran on while nobody saw it.
    property bool missed: false

    readonly property real gutter: KanteStyle.unit(30)
    readonly property real foot: KanteStyle.unit(14)

    signal step(real seconds)
    /** The clock stopped: bars and needles go down, once. */
    signal rest()
    /** Seen again after music went by unseen: what a history holds is no longer the last. */
    signal lost()

    implicitHeight: KanteStyle.unit(76)
    Accessible.role: Accessible.Graphic

    function note() {
        if (live && !seen) {
            missed = true
        }
    }
    onLiveChanged: note()
    onSeenChanged: note()
    onRunningChanged: {
        if (!running) {
            rest()
        } else if (missed) {
            missed = false
            lost()
        }
    }

    Timer {
        property real last: 0
        // A held-up window must not make one huge step.
        readonly property real longest: 0.2
        interval: display.interval
        repeat: true
        running: display.running
        onRunningChanged: last = Date.now()
        onTriggered: {
            var now = Date.now()
            display.step(Math.min(longest, (now - last) / 1000))
            last = now
        }
    }
}
