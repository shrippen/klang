import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "block.js" as Block

// One album's window: its cover behind the glass, as bright as it was heard lately. While it
// plays it has a yellow frame, its lamp moves with the music and somebody passes.
//
//     ▁▁▁▁▁▁▁   lintel
//    │ ▌ │   │   glass with mullions, curtain
//    ▔▔▔▔▔▔▔▔▔   sill; under it the artist's mark
FocusScope {
    id: home

    /** The Block page. */
    required property var host
    required property var album
    // What this window has of its own: curtains, flowers.
    required property int seed

    objectName: "window-" + album.id

    readonly property real glassSize: Math.round(width * Block.GLASS)
    readonly property bool playing: host.playing === album.id
    readonly property bool dimmed: host.silent && host.rung.id !== album.id
    readonly property real lit: host.lightOf(album)
    readonly property bool mark: !playing && host.playingArtist !== "" && album.artist === host.playingArtist
    readonly property bool motion: KanteStyle.motion && Kirigami.Units.longDuration > 0
    // Something in this window moves.
    readonly property bool lively: motion && playing && host.sounding
    readonly property color lamp: "#ffb24a"
    readonly property color wood: "#2b1a12"
    readonly property string words: album.name + "\n" + album.artist + " · " + host.yearText(album)
        + "\n" + host.agoText(album)

    focus: true
    activeFocusOnTab: host.selected === album.id
    Accessible.role: Accessible.Button
    Accessible.name: album.name + ", " + album.artist + ", " + host.yearText(album) + ", " + host.agoText(album)
        + (playing ? host.t(", läuft", ", playing") : "")
    Accessible.onPressAction: host.press(album)

    // Lamp light on the wall around a lit window.
    ShaderEffect {
        visible: home.lit > 0.25 && !home.dimmed
        anchors.centerIn: frame
        width: home.glassSize * 2.1
        height: width
        property real strength: home.playing ? 0.95 : 0.6 * home.lit
        property color tone: home.lamp
        fragmentShader: "qrc:/klang/shaders/block-glow.frag.qsb"
    }

    // The lintel.
    KantePolygon {
        anchors { bottom: frame.top; horizontalCenter: frame.horizontalCenter }
        width: frame.width + KanteStyle.unit(6)
        height: Math.max(4, home.height * 0.055)
        fillColor: "#8d7260"
        cutTopRight: height * 0.8
        cutBottomLeft: 0
    }

    // The recess in the brick.
    Rectangle {
        id: frame
        x: Math.round((home.width - width) / 2)
        y: Math.round(home.height * 0.15)
        width: home.glassSize + 2 * KanteStyle.unit(3)
        height: width
        color: home.wood
        border.width: 1
        border.color: "#100906"
    }

    Item {
        id: glass
        anchors.centerIn: frame
        width: home.glassSize
        height: width
        clip: true

        Cover {
            id: art
            anchors.fill: parent
            app: home.host.app
            art: home.album.cover || null
            pixels: 300
            cut: 0
        }
        // Dark where nobody was for long: the night in the glass.
        Rectangle {
            anchors.fill: parent
            color: "#0a0d1c"
            opacity: (1 - home.lit) * 0.84
        }
        Rectangle {
            id: warm
            anchors.fill: parent
            color: home.lamp
            // With the music: the lamp flickers a little, never dark. Without a picture the
            // lamp alone says that the window is lit.
            opacity: home.lively ? 0.05 + 0.3 * Math.min(1, home.host.app.level)
                : home.lit * (art.shown ? 0.1 : 0.6)
        }
        // Somebody crosses the room.
        Item {
            id: guest
            visible: home.lively
            width: parent.width * 0.3
            height: parent.height * 0.55
            y: parent.height - height
            x: -width
            opacity: 0.72

            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width * 0.5
                height: width
                radius: width / 2
                color: "#160c08"
            }
            Rectangle {
                y: parent.width * 0.46
                width: parent.width
                height: parent.height - y
                topLeftRadius: width / 2
                topRightRadius: width / 2
                color: "#160c08"
            }

            SequentialAnimation on x {
                running: guest.visible
                loops: Animation.Infinite
                PauseAnimation { duration: 2500 }
                NumberAnimation { from: -guest.width; to: glass.width; duration: 7000 }
                PauseAnimation { duration: 5000 }
                NumberAnimation { from: glass.width; to: -guest.width; duration: 8000 }
            }
        }
        // Mullions: a window, not a picture frame.
        Rectangle { x: Math.round(parent.width / 2); width: 1; height: parent.height; color: home.wood; opacity: 0.7 }
        Rectangle { y: Math.round(parent.height * 0.3); width: parent.width; height: 1; color: home.wood; opacity: 0.7 }
        // Curtains drawn back, in some rooms.
        Repeater {
            model: home.seed % 3 === 0 ? [0, 1] : home.seed % 7 === 1 ? [home.seed % 2] : []
            delegate: Rectangle {
                required property int modelData
                width: glass.width * 0.11
                height: glass.height
                x: modelData === 0 ? 0 : glass.width - width
                bottomRightRadius: modelData === 0 ? width : 0
                bottomLeftRadius: modelData === 1 ? width : 0
                color: ["#7c2f26", "#3f5a4c", "#8a6a2c", "#4a3a62"][(home.seed >>> 5) % 4]
                opacity: 0.45 + 0.45 * home.lit
            }
        }
        // The glass catches the sky.
        Rectangle {
            x: parent.width * 0.62
            y: -parent.height * 0.3
            width: parent.width * 0.16
            height: parent.height * 1.6
            rotation: 35
            color: "#ffffff"
            opacity: 0.05
        }
    }

    // Playing: the yellow frame.
    Rectangle {
        visible: home.playing || (home.host.silent && home.host.rung.id === home.album.id)
        anchors { fill: frame; margins: -KanteStyle.unit(1) }
        color: "transparent"
        border.width: KanteStyle.unit(3)
        border.color: KanteStyle.stageLabelColor("yellow")
    }

    // The sill and what it throws.
    Rectangle {
        id: sill
        anchors { top: frame.bottom; horizontalCenter: frame.horizontalCenter }
        width: frame.width + KanteStyle.unit(10)
        height: KanteStyle.unit(5)
        color: "#a58a72"
        Rectangle { width: parent.width; height: 1; color: "#d8c3a4" }
    }
    Rectangle {
        anchors { top: sill.bottom; horizontalCenter: sill.horizontalCenter }
        width: sill.width - KanteStyle.unit(4)
        height: KanteStyle.unit(6)
        gradient: Gradient {
            GradientStop { position: 0; color: "#90000000" }
            GradientStop { position: 1; color: "#00000000" }
        }
    }
    // A flower box, here and there.
    Item {
        visible: home.seed % 5 === 2
        anchors { bottom: sill.top; left: frame.left; leftMargin: KanteStyle.unit(4) }
        width: frame.width * 0.45
        height: KanteStyle.unit(11)

        Repeater {
            model: 5
            delegate: Rectangle {
                required property int index
                x: index * parent.width / 5.5
                y: (index % 2) * KanteStyle.unit(3)
                width: KanteStyle.unit(8)
                height: width
                radius: width / 2
                color: index === 1 ? "#c4574a" : "#4f6b3d"
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: KanteStyle.unit(5)
            color: "#6b3a25"
        }
    }

    // The same hands as what plays.
    Rectangle {
        visible: home.mark
        anchors { top: sill.bottom; topMargin: KanteStyle.unit(3); horizontalCenter: frame.horizontalCenter }
        width: frame.width * 0.5
        height: KanteStyle.unit(3)
        color: KanteStyle.stageLabelColor("cyan")
    }

    // The rest of the house steps back into the silence.
    Rectangle {
        visible: home.dimmed
        anchors { fill: frame; topMargin: -KanteStyle.unit(8); bottomMargin: -KanteStyle.unit(8) }
        color: "#07060c"
        opacity: 0.66
    }

    // Where the keys are.
    Rectangle {
        visible: home.activeFocus && home.host.keyed
        anchors { fill: frame; margins: -KanteStyle.unit(6) }
        color: "transparent"
        border.width: KanteStyle.unit(2)
        border.color: "#fff6e0"
    }

    HoverHandler {
        id: over
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        onTapped: {
            home.host.keyed = false
            home.forceActiveFocus()
            home.host.press(home.album)
        }
    }
    KanteHoverTip {
        text: over.hovered || (home.activeFocus && home.host.keyed) ? home.words : ""
    }
}
