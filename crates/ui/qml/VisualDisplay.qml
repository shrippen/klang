import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "visual.js" as Sound

// What klang's own visualizers share: the sound, smoothed, and a picture in the cover's cut
// shape. Each one holds its picture as items and shaders and gives `move(seconds, sound)`,
// which changes only their numbers. Their colours are Kante's dark ones in every theme: a picture, like a cover.
LiveDisplay {
    id: visual

    default property alias picture: scene.data

    /** The cover's colour, "transparent" if not known. */
    property color tint: "transparent"
    /** Reduced motion: nothing turns or travels. */
    readonly property bool calm: !KanteStyle.motion || Kirigami.Units.longDuration === 0

    // What is heard now: 32 bins, loudness and bass, smoothed so no brightness jumps.
    property var spectrum: Sound.zeros(Sound.BINS)
    property real level: 0
    property real low: 0
    property var levelSpring: [0, 0]
    property var lowSpring: [0, 0]
    /** A beat was heard since the last step; `quiet`: seconds without one. */
    property bool beat: false
    property real quiet: longQuiet
    property int heardBeats: -1

    /** Without a beat this long, the picture follows the sound alone. */
    readonly property real longQuiet: 2
    readonly property real cut: Math.min(KanteStyle.chamfer * 2, width * 0.1)

    function move(seconds, sound) {}

    function hear(seconds) {
        var beats = app.beats
        beat = heardBeats >= 0 && beats !== heardBeats
        heardBeats = beats
        quiet = beat ? 0 : quiet + seconds
        spectrum = bins()
        var loud = Sound.clamp(app.level)
        var bass = Sound.clamp(app.low)
        level = Sound.clamp(Sound.spring(levelSpring, loud, seconds, loud > level ? 22 : 5))
        low = Sound.clamp(Sound.spring(lowSpring, bass, seconds, bass > low ? 26 : 7))
    }

    onStep: function (seconds, sound) {
        if (!app) {
            return
        }
        if (sound === LiveDisplay.Step.Playing) {
            hear(seconds)
        } else {
            // Beats of the pause are no beats; the picture stands as it is.
            beat = false
            heardBeats = -1
        }
        move(seconds, sound)
    }
    onPose: {
        spectrum = Sound.posedSpectrum(0)
        level = Sound.POSED_LEVEL
        low = Sound.POSED_LOW
    }

    Item {
        id: scene
        objectName: "plot"
        anchors.fill: parent
        layer.enabled: true
        layer.effect: ShaderEffect {
            property size size: Qt.size(scene.width, scene.height)
            property real cut: visual.cut
            fragmentShader: "qrc:/klang/shaders/vis-cut.frag.qsb"
        }
    }
}
