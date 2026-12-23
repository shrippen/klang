import QtQuick
import org.kde.kirigami as Kirigami
import Kante

// The bar at night, with Runa in it. It moves a little: she blinks, her mouth while a line
// comes, her head on the beats and toward the person typing; the record turns. Paused, only
// the blink is left, and with animations off not even that.
//
//   ThekeRoom ▸ ThekeRuna ▸ the counter ▸ ThekeArms ▸ ThekeCounter (deck, cup, sleeve)
Item {
    id: scene

    /** The Theke page. */
    required property var host

    readonly property bool motion: KanteStyle.motion && Kirigami.Units.longDuration > 0
    // The board (600 by 620) fits the item, standing on its lower edge; the counter's front
    // goes below it.
    readonly property real unit: Math.min(width / 560, height / 560)
    readonly property real boardX: (width - 600 * unit) / 2
    readonly property real boardY: Math.min(height - 590 * unit, (height - 590 * unit) * 0.75)
    readonly property real counterY: boardY + 520 * unit
    readonly property bool sounding: host.sounding

    readonly property int blinkMs: 130
    readonly property int talkMs: 130
    // Mouth movements for one line.
    readonly property int syllables: 9
    property int said: 0
    property bool reaching: false

    function reach() {
        if (!motion) {
            return
        }
        reaching = true
        reached.restart()
    }

    clip: true

    Accessible.role: Accessible.Graphic
    Accessible.name: host.t("Runa hinter dem Tresen, ein Regal voller Platten.",
                            "Runa behind the counter, a shelf full of records.")

    ThekeRoom {
        anchors.fill: parent
        unit: scene.unit
        lampX: scene.boardX + 300 * scene.unit
        counterY: scene.counterY
    }

    Item {
        x: scene.boardX
        y: scene.boardY
        transform: Scale { xScale: scene.unit; yScale: scene.unit }

        ThekeRuna {
            objectName: "runa"
            pose: scene.reaching ? ThekeRuna.Pose.Reach : scene.host.listening ? ThekeRuna.Pose.Listen : ThekeRuna.Pose.Rest
            blinking: blink.shut
            mouthOpen: scene.said > 0 && scene.said % 2 === 1
            nod: scene.sounding && scene.motion && dip.running ? 4 : 0

            Behavior on nod { NumberAnimation { duration: 90 } }
        }
    }

    // The counter runs the whole width.
    Rectangle {
        y: scene.counterY
        width: parent.width
        height: parent.height - y
        color: "#24140f"

        Rectangle { width: parent.width; height: 14 * scene.unit; color: "#8a5230" }
        Rectangle { width: parent.width; height: 2 * scene.unit; color: "#d99a5b" }
        Repeater {
            model: Math.ceil(scene.width / (110 * scene.unit))
            Rectangle {
                required property int index
                x: index * 110 * scene.unit + 10 * scene.unit
                y: 26 * scene.unit
                width: 90 * scene.unit
                height: parent.height - y - 10 * scene.unit
                color: "#2f1a13"
            }
        }
    }

    Item {
        x: scene.boardX
        y: scene.boardY
        transform: Scale { xScale: scene.unit; yScale: scene.unit }

        ThekeArms { reaching: scene.reaching }
        ThekeCounter {
            objectName: "counter"
            app: scene.host.app
            art: scene.host.song ? scene.host.song.cover || null : null
            loaded: scene.host.song !== null
            turning: scene.sounding
            motion: scene.motion
        }
    }

    // A rare blink, at uneven times.
    Timer {
        id: blink
        property bool shut: false
        running: scene.motion && scene.visible
        repeat: true
        interval: 4000
        onTriggered: {
            shut = !shut
            interval = shut ? scene.blinkMs : 3000 + Math.random() * 4000
        }
    }
    Timer {
        running: scene.said > 0
        repeat: true
        interval: scene.talkMs
        onTriggered: scene.said--
    }
    Timer { id: dip; interval: 120 }
    Timer { id: reached; interval: 1100; onTriggered: scene.reaching = false }

    Connections {
        target: scene.host
        function onLineChanged() {
            scene.said = scene.motion ? scene.syllables : 0
        }
    }
    Connections {
        target: scene.host.app
        function onBeatsChanged() {
            if (scene.sounding && scene.motion) {
                dip.restart()
            }
        }
    }
}
