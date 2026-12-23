import QtQuick
import QtQuick.Window
import bild.pane

// The picture from Rust with plain Qt Quick over it: text and a half-transparent card must
// blend with it, or the mode could not lay its signs over the ride.
Window {
    id: page
    visible: true
    width: Trial.width
    height: Trial.height
    title: "Bild aus Rust"

    Pane {
        id: pane
        anchors.fill: parent
        // Stands in for the music: a beat at 120 BPM, set from QML like a value of KlangApp.
        level: Math.pow(1 - (clock.elapsedTime * 2) % 1, 2)
    }

    FrameAnimation {
        id: clock
        running: true
        onTriggered: pane.time = elapsedTime
    }

    Rectangle {
        anchors { left: parent.left; bottom: parent.bottom; margins: 24 }
        width: label.width + 32
        height: label.height + 24
        color: "#99000000"
        Text {
            id: label
            anchors.centerIn: parent
            color: "white"
            font.pixelSize: 22
            text: Trial.name
        }
    }

    // What a window goes through: another size on each tick, gone on every fourth.
    Timer {
        property int ticks: 0
        interval: 400
        repeat: true
        running: Trial.restless
        onTriggered: {
            ticks += 1
            page.visible = ticks % 4 !== 0
            page.width = Trial.width - 40 * (ticks % 5)
        }
    }

    Timer {
        interval: Trial.seconds * 1000
        running: true
        onTriggered: {
            if (Trial.shot === "") {
                Qt.exit(0)
                return
            }
            page.contentItem.grabToImage(result => Qt.exit(result.saveToFile(Trial.shot) ? 0 : 1))
        }
    }
}
