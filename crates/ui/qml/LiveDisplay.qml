import QtQuick
import Kante

// What the moving displays share: one step for each frame of the screen, only while there is
// sound to see (and a moment after, to come to rest), and the room for the marks of their axes.
//
//   ┌gutter┬─────────────┐
//   │  -12 │    plot     │
//   ├──────┴─────────────┤
//   └ foot ──────────────┘
Item {
    id: display

    /** What a step follows: the sound heard now, or none, on the way to rest. */
    enum Step { Playing, Resting }

    /** The KlangApp object. */
    property var app
    /** A song is running (not paused, not stopped). */
    property bool live: false
    /** A still picture to choose from: a made-up moment, until it is `live`. */
    property bool posed: false
    /** False where the display is scrolled out of its list. */
    property bool inSight: true

    /** Frames are drawn: live and seen, or coming to rest. */
    readonly property bool running: seen && (live || settling)
    readonly property bool seen: visible && inSight
        && Window.visibility !== Window.Hidden && Window.visibility !== Window.Minimized
    property bool settling: false
    /** Seconds it takes to come to rest. */
    property real settle: 0.8
    property real toRest: 0
    /** How fast travelling things travel, 0..1: eased at pause and start. */
    property real pace: 1
    /** Steps drawn so far. */
    property int steps: 0
    // Music ran on while nobody saw it.
    property bool missed: false

    readonly property real gutter: KanteStyle.unit(30)
    readonly property real foot: KanteStyle.unit(14)

    signal step(real seconds, int sound)
    /** At rest: bars and needles are down. */
    signal rest()
    /** Seen again after music went by unseen: what a history holds is no longer the last. */
    signal lost()
    /** Show the made-up moment. */
    signal pose()

    implicitHeight: KanteStyle.unit(76)
    Accessible.role: Accessible.Graphic

    // The spectrum heard last, parsed once per report.
    property string heardText: "[]"
    property var heardBins: []
    function bins() {
        var text = app ? app.spectrum : "[]"
        if (text !== heardText) {
            heardText = text
            heardBins = JSON.parse(text)
        }
        return heardBins
    }

    /** One frame of `seconds` while the sound plays. */
    function advance(seconds) {
        pace = Math.min(1, pace + seconds / 0.3)
        step(seconds, LiveDisplay.Step.Playing)
        steps++
    }
    // A frame of the screen: with the sound, or on the way to rest.
    function animate(seconds) {
        if (live) {
            advance(seconds)
            return
        }
        toRest -= seconds
        pace = Math.max(0, pace - seconds / (settle * 0.8))
        step(seconds, LiveDisplay.Step.Resting)
        steps++
        if (toRest <= 0) {
            stop()
        }
    }
    function stop() {
        settling = false
        pace = 0
        rest()
    }

    // Music that went by unseen leaves a gap in what was kept.
    function note() {
        if (live && !seen) {
            missed = true
        }
        if (live && seen && missed) {
            missed = false
            lost()
        }
    }
    onLiveChanged: {
        note()
        // A preview just stands where it is.
        if (live || posed) {
            settling = false
        } else if (seen) {
            toRest = settle
            settling = true
        } else {
            stop()
        }
    }
    onSeenChanged: {
        note()
        if (!seen && settling) {
            stop()
        }
    }
    Component.onCompleted: {
        if (posed && !live) {
            pose()
        }
    }

    FrameAnimation {
        // A held-up window must not make one huge step.
        readonly property real longest: 0.1
        running: display.running
        onTriggered: display.animate(Math.min(longest, frameTime))
    }
}
