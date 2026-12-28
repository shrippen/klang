import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import ".."

// The carriage: cut-corner panes in a dark warm wall, one landscape gliding past behind them
// (shaders/linie-land.frag), the song's cover as a framed poster on the wall. The landscape
// moves while music runs, as fast as the song's tempo, and stands within a second when it
// does not; standing, nothing is repainted.
Item {
    id: carriage

    /** The Linie page. */
    required property var host

    readonly property bool motion: KanteStyle.motion && Kirigami.Units.longDuration > 0
    readonly property real bpm: host.heard.song && host.heard.song.bpm || 0
    // Landscape speed: 1 at `bpmPace` beats a minute, `calm` when nobody knows the tempo.
    readonly property real bpmPace: 110
    readonly property real calm: 0.7
    readonly property real pace: !host.heard.running || host.onStation || !motion ? 0
        : bpm > 0 ? Math.max(0.6, Math.min(1.6, bpm / bpmPace)) : calm
    // How fast the speed follows the pace, per second.
    readonly property real ease: 6
    readonly property alias running: frames.running

    property real speed: 0
    property real distance: 0
    property real beat: 0

    readonly property bool posted: host.heard.song !== null
    readonly property real posterSize: Math.min(height * 0.42, width * 0.17, KanteStyle.unit(170))
    readonly property real wall: posted ? posterSize + 2 * host.margin : host.margin
    readonly property int panes: width < KanteStyle.unit(700) ? 2 : 3

    FrameAnimation {
        id: frames
        running: carriage.visible && (carriage.pace > 0 || carriage.speed > 0)
        onTriggered: {
            var dt = Math.min(frameTime, 0.1)
            var speed = carriage.speed + (carriage.pace - carriage.speed) * Math.min(1, dt * carriage.ease)
            carriage.speed = carriage.pace === 0 && speed < 0.03 ? 0 : speed
            carriage.distance += carriage.speed * dt
        }
    }

    Connections {
        target: carriage.host.app
        function onBeatsChanged() {
            if (carriage.pace > 0) {
                jolt.restart()
            }
        }
    }
    NumberAnimation {
        id: jolt
        target: carriage
        property: "beat"
        from: 1
        to: 0
        duration: 350
    }

    ShaderEffect {
        anchors.fill: parent
        property size pixels: Qt.size(width, height)
        property real distance: carriage.distance
        property real hour: carriage.host.hour
        property real sway: carriage.beat
        property real wall: carriage.wall
        property real panes: carriage.panes
        property real margin: KanteStyle.unit(14)
        fragmentShader: "qrc:/klang/shaders/linie-land.frag.qsb"
    }

    // The poster, in its frame, the song playing named under it.
    Column {
        visible: carriage.posted && !carriage.host.narrow
        anchors { top: frame.bottom; topMargin: KanteStyle.unit(8); left: frame.left; right: frame.right }
        Repeater {
            model: carriage.posted ? [carriage.host.heard.song.title, carriage.host.heard.song.artist] : []
            delegate: Text {
                required property string modelData
                required property int index
                width: parent.width
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: modelData
                color: KanteStyle.stageTextColor
                opacity: index === 0 ? 1 : 0.65
                font: KanteStyle.smallFont
            }
        }
    }
    Rectangle {
        id: frame
        visible: carriage.posted
        x: carriage.host.margin - KanteStyle.unit(5)
        anchors.verticalCenter: parent.verticalCenter
        width: carriage.posterSize + KanteStyle.unit(10)
        height: width
        color: "transparent"
        border.width: KanteStyle.unit(2)
        border.color: KanteStyle.stageLabelColor("orange")

        Cover {
            anchors { fill: parent; margins: KanteStyle.unit(5) }
            app: carriage.host.app
            art: carriage.host.heard.song ? carriage.host.heard.song.cover || null : null
            pixels: 300
            cut: KanteStyle.chamferSmall
        }
    }
}
