import QtQuick
import Kante

// The ground floor: the door under its lamp, the bell plates, a record shop still open, a
// bicycle, the pavement.
Item {
    id: ground

    /** The Block page. */
    required property var host
    required property real night

    readonly property real u: height / 100

    Rectangle {
        anchors.fill: parent
        color: Qt.darker("#5a4033", 1 + 0.45 * ground.night)
    }
    // Courses of stone.
    Repeater {
        model: 5
        delegate: Rectangle {
            required property int index
            y: (index + 1) * 15 * ground.u
            width: ground.width
            height: 1
            color: "#38251c"
        }
    }

    // The door.
    Rectangle {
        id: door
        x: Math.round(ground.width / 2 - width / 2)
        y: 24 * ground.u
        width: 50 * ground.u
        height: 68 * ground.u
        color: "#8d7260"
        Rectangle {
            anchors { fill: parent; margins: 4 * ground.u; bottomMargin: 0 }
            color: "#27403a"
            Rectangle {
                anchors { top: parent.top; horizontalCenter: parent.horizontalCenter; topMargin: 6 * ground.u }
                width: parent.width * 0.7
                height: 18 * ground.u
                color: "#f2c57a"
                opacity: ground.host.silent ? 0.2 : 0.35 + 0.5 * ground.night
            }
            Rectangle { x: parent.width / 2; width: 2; height: parent.height; color: "#162824" }
            Rectangle {
                x: parent.width / 2 - 6 * ground.u
                y: parent.height * 0.6
                width: 3 * ground.u
                height: width
                radius: width / 2
                color: "#d9b36a"
            }
        }
    }
    // The lamp over it.
    ShaderEffect {
        anchors.horizontalCenter: door.horizontalCenter
        y: 16 * ground.u - height / 2
        width: 90 * ground.u
        height: width
        property real strength: 0.2 + 0.6 * ground.night
        property color tone: "#ffc56a"
        fragmentShader: "qrc:/klang/shaders/block-glow.frag.qsb"
    }
    Rectangle {
        anchors.horizontalCenter: door.horizontalCenter
        y: 13 * ground.u
        width: 14 * ground.u
        height: 7 * ground.u
        color: "#ffe2a8"
    }
    // Bell plates beside the door.
    Grid {
        anchors { left: door.right; leftMargin: 7 * ground.u }
        y: 42 * ground.u
        columns: 2
        spacing: 3 * ground.u
        Repeater {
            model: 8
            delegate: Rectangle {
                width: 9 * ground.u
                height: 6 * ground.u
                color: "#c9a56a"
                Rectangle {
                    x: parent.width - width - 1
                    anchors.verticalCenter: parent.verticalCenter
                    width: height
                    height: parent.height * 0.5
                    radius: height / 2
                    color: "#3a2a18"
                }
            }
        }
    }

    // The shop on the corner.
    Item {
        visible: ground.width > 260 * ground.u
        x: 14 * ground.u
        y: 22 * ground.u
        width: Math.min(door.x - 34 * ground.u, 120 * ground.u)
        height: 70 * ground.u

        Rectangle { anchors.fill: parent; color: "#241812" }
        Rectangle {
            anchors { fill: parent; margins: 4 * ground.u; topMargin: 22 * ground.u }
            color: "#c98a46"
            opacity: 0.3 + 0.35 * ground.night
        }
        // Records on their sleeves.
        Row {
            anchors { bottom: parent.bottom; bottomMargin: 8 * ground.u; horizontalCenter: parent.horizontalCenter }
            spacing: 5 * ground.u
            Repeater {
                model: ["#b8543f", "#3f6f6a", "#d3b257", "#5b4a7a"]
                delegate: Rectangle {
                    required property string modelData
                    width: 19 * ground.u
                    height: width
                    color: modelData
                    Rectangle {
                        anchors.centerIn: parent
                        width: parent.width * 0.6
                        height: width
                        radius: width / 2
                        color: "#140f0e"
                    }
                }
            }
        }
        Text {
            textFormat: Text.PlainText
            anchors { top: parent.top; horizontalCenter: parent.horizontalCenter; topMargin: 4 * ground.u }
            text: ground.host.t("PLATTEN", "RECORDS")
            color: KanteStyle.stageLabelColor("cyan")
            font.family: KanteStyle.smallFont.family
            font.pixelSize: Math.max(8, 12 * ground.u)
            font.letterSpacing: 2 * ground.u
            font.bold: true
        }
    }

    // A bicycle leaning on the wall.
    Item {
        visible: ground.width > 260 * ground.u
        x: ground.width - 74 * ground.u
        y: 56 * ground.u
        width: 60 * ground.u
        height: 36 * ground.u

        Repeater {
            model: [0, 34]
            delegate: Rectangle {
                required property int modelData
                x: modelData * ground.u
                y: parent.height - height
                width: 26 * ground.u
                height: width
                radius: width / 2
                color: "transparent"
                border.width: 2
                border.color: "#15100e"
            }
        }
        Rectangle { x: 12 * ground.u; y: 15 * ground.u; width: 36 * ground.u; height: 2; color: "#8c3b2c" }
        Rectangle { x: 16 * ground.u; y: 4 * ground.u; width: 2; height: 20 * ground.u; rotation: -20; color: "#8c3b2c" }
        Rectangle { x: 40 * ground.u; y: 4 * ground.u; width: 2; height: 20 * ground.u; rotation: -24; color: "#8c3b2c" }
        Rectangle { x: 10 * ground.u; y: 3 * ground.u; width: 9 * ground.u; height: 3; color: "#15100e" }
    }

    // The pavement.
    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width
        height: 8 * ground.u
        color: "#2c2830"
        Rectangle { width: parent.width; height: 1; color: "#6c6470" }
    }
}
