import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "visual.js" as Sound

// What klang's own visualizers share: the sound, smoothed, and a picture in the cover's cut
// shape, repainted once a step. Each one gives `advance(seconds)` and `draw(ctx, w, h)`.
// Their colours are Kante's dark ones in every theme: a picture, like a cover.
LiveDisplay {
    id: visual

    /** The cover's colour, "transparent" if not known. */
    property color tint: "transparent"
    /** Reduced motion: nothing turns or travels. */
    readonly property bool calm: !KanteStyle.motion || Kirigami.Units.longDuration === 0

    // What is heard now: 32 bins, loudness and bass, smoothed so no brightness jumps.
    property var spectrum: Sound.zeros(Sound.BINS)
    property real level: 0
    property real low: 0
    /** A beat was heard since the last step; `quiet`: seconds without one. */
    property bool beat: false
    property real quiet: longQuiet
    property int heardBeats: -1
    property int steps: 0

    /** Without a beat this long, the picture follows the sound alone. */
    readonly property real longQuiet: 2
    readonly property real cut: Math.min(KanteStyle.chamfer * 2, width * 0.1)

    function advance(seconds) {}
    function draw(ctx, w, h) {}
    /** Draws anew, also standing still. */
    function repaint() {
        plot.requestPaint()
    }

    onStep: function (seconds) {
        if (!app) {
            return
        }
        var beats = app.beats
        beat = heardBeats >= 0 && beats !== heardBeats
        heardBeats = beats
        quiet = beat ? 0 : quiet + seconds

        spectrum = JSON.parse(app.spectrum)
        level = Sound.follow(level, Sound.clamp(app.level), seconds, 0.08, 0.45)
        low = Sound.follow(low, Sound.clamp(app.low), seconds, 0.06, 0.3)

        advance(seconds)
        steps++
        plot.requestPaint()
    }
    // Beats of the pause are no beats; the picture stands as it is.
    onRest: heardBeats = -1
    onCalmChanged: plot.requestPaint()
    onTintChanged: plot.requestPaint()

    KanteCanvas {
        id: plot
        objectName: "plot"
        anchors.fill: parent
        onPaint: {
            var ctx = getContext("2d")
            var c = visual.cut
            ctx.reset()
            ctx.beginPath()
            ctx.moveTo(0, 0)
            ctx.lineTo(width - c, 0)
            ctx.lineTo(width, c)
            ctx.lineTo(width, height)
            ctx.lineTo(c, height)
            ctx.lineTo(0, height - c)
            ctx.closePath()
            ctx.clip()
            visual.draw(ctx, width, height)
        }
    }
}
